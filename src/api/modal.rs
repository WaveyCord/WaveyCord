//! Asks for text in Discord's own modal, with its text field and button, over User
//! Settings. Bindings adapted from Sunbird (EUPL-1.2); see THIRD_PARTY.md.
use super::{
    App,
    messages::{self, ViewId},
};
use crate::ui::{self, AnyElement, Button, Div, Handler, PressVtable, SharedString};
use phoenix_hook::image::Image;
use phoenix_sigs::{
    index::Index,
    locate::{
        abi::{Abi, Arg::Ptr},
        dismiss_stack::{DismissStack, dismiss_stack},
        fields::{Placeholders, TextFields, ValueArg, text_fields},
        modal::{self, Modal},
        settings,
    },
};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering, fence},
    },
};

/// `render(out, layer, window, context) -> out`.
type LayerFn = unsafe extern "C" fn(
    *mut AnyElement,
    *mut c_void,
    *mut c_void,
    *const *mut c_void,
) -> *mut AnyElement;

/// What to ask for.
pub struct Prompt {
    pub title: &'static str,
    pub description: &'static str,
    /// Shown while the field is empty.
    pub placeholder: &'static str,
    /// What the field starts with.
    pub value: String,
    /// Takes the text once Save is pressed.
    pub save: fn(&str, &App),
}

pub struct Found {
    symbols: Symbols,
    layer: usize,
}

struct Symbols {
    modal: Modal,
    fields: TextFields,
    escape: Option<Escape>,
}

/// Mana's stack of what Escape closes, topmost first.
struct Escape {
    stack: DismissStack,
    /// Like the stack's own handler vtable, with our call and nothing to drop.
    vtable: [usize; 6],
}

/// An `Entity<FieldState>`.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
struct Entity {
    id: ViewId,
    rest: [u64; 3],
}

#[repr(C, align(16))]
struct Scratch([u8; 0x800]);

/// The app and the weak handle of the field it is a context of.
#[repr(C)]
struct Context {
    app: *mut c_void,
    weak: Entity,
}

#[repr(C)]
struct RawString {
    cap: usize,
    ptr: *const u8,
    len: usize,
}

static SYMBOLS: OnceLock<Symbols> = OnceLock::new();
static LAYER: OnceLock<LayerFn> = OnceLock::new();
static SAVE: Handler = Handler::new([save; 3]);
static CLOSE: Handler = Handler::new([close; 3]);
static CARD: PressVtable = PressVtable::new(card_press);
static SCRIM: PressVtable = PressVtable::new(scrim_press);

thread_local! {
    static OPEN: RefCell<Option<Prompt>> = const { RefCell::new(None) };
    /// Whether the field still has to be given the prompt's value.
    static FILL: Cell<bool> = const { Cell::new(false) };
    /// The dialog's field, made once and kept.
    static FIELD: Cell<Option<Entity>> = const { Cell::new(None) };
    /// The view of User Settings.
    static VIEW: Cell<Option<ViewId>> = const { Cell::new(None) };
    /// Whether the press being dispatched was on the dialog itself.
    static ON_CARD: Cell<bool> = const { Cell::new(false) };
}

impl Scratch {
    const fn new() -> Self {
        Self([0; 0x800])
    }

    /// Writes `value` over a default that owns nothing.
    fn put<T>(&mut self, at: usize, value: T) {
        assert!(at + size_of::<T>() <= self.0.len());
        unsafe {
            self.0
                .as_mut_ptr()
                .add(at)
                .cast::<T>()
                .write_unaligned(value)
        };
    }
}

pub fn ready() -> bool {
    LAYER.get().is_some()
}

pub(super) fn install(image: &'static Image<'static>, found: Found) -> Result<(), String> {
    let _ = SYMBOLS.set(found.symbols);
    // SAFETY: Discord's threads have not started, and the detour has the ABI
    // the locator checked.
    unsafe {
        let original = image
            .hook_entry(found.layer, layer_detour as *const () as usize)
            .map_err(|error| error.to_string())?;
        let _ = LAYER.set(std::mem::transmute::<usize, LayerFn>(original));
    }
    Ok(())
}

pub(super) fn locate(index: &Index<'_>) -> Result<Found, String> {
    let (into_any, div) = ui::div_layout().ok_or("page elements take no clicks")?;
    std::thread::scope(|scope| {
        let fields = scope.spawn(|| text_fields(index));
        let layer = scope.spawn(|| settings::settings_layer(index));
        let stack = scope.spawn(|| dismiss_stack(index));
        let modal = modal::modal(index, into_any, &div)?;
        let join = |_| "dialog lookup panicked".to_owned();
        let layer = layer.join().map_err(join)??;
        Abi::sret(&[Ptr, Ptr, Ptr]).check(index, "settings layer", layer)?;
        let read = |at: usize| index.image.read_usize(at);
        let escape = stack.join().map_err(join)?.ok().and_then(|stack| {
            let call = escape as *const () as usize;
            Some(Escape {
                vtable: [
                    0,
                    read(stack.on_dismiss + 8)?,
                    read(stack.on_dismiss + 16)?,
                    call,
                    call,
                    call,
                ],
                stack,
            })
        });
        let symbols = Symbols {
            modal,
            fields: fields.join().map_err(join)??,
            escape,
        };
        Ok(Found { symbols, layer })
    })
}

/// Opens a dialog for `prompt` over the settings.
pub fn ask(prompt: Prompt, app: &App) {
    OPEN.set(Some(prompt));
    FILL.set(true);
    unsafe { messages::redraw(VIEW.get(), app.as_ptr()) };
}

unsafe fn dismiss(app: *mut c_void) {
    if OPEN.take().is_some() {
        unsafe { messages::redraw(VIEW.get(), app) };
    }
}

/// Draws the dialog over the settings.
unsafe extern "C" fn layer_detour(
    out: *mut AnyElement,
    layer: *mut c_void,
    window: *mut c_void,
    cx: *const *mut c_void,
) -> *mut AnyElement {
    let result = unsafe { LAYER.wait()(out, layer, window, cx) };
    VIEW.set(unsafe { messages::current_view(window.cast()) });
    if !cx.is_null()
        && let Some(symbols) = SYMBOLS.get()
    {
        unsafe {
            let app = cx.read();
            let dialog = OPEN.with_borrow(|prompt| dialog(symbols, prompt.as_ref()?, window, app));
            if let Some(dialog) = dialog {
                ui::cover(out, dialog);
                on_escape(symbols, window, app);
            }
        }
    }
    result
}

unsafe fn dialog(
    symbols: &Symbols,
    prompt: &Prompt,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Div> {
    let found = &symbols.modal;
    let mut input = unsafe { input(symbols, prompt, window, app)? };
    let mut save = ui::button("waveycord-prompt-save", "Save", &SAVE)?;
    let mut body = ui::full_column()?;
    ui::push_child(&mut body, &mut input);
    let mut modal = Scratch::new();
    // SAFETY: Discord's own builders in the order it calls them, each moving
    // its arguments into buffers larger than its types.
    unsafe {
        let new: unsafe extern "C" fn(*mut Scratch, *const SharedString) -> *mut Scratch =
            std::mem::transmute(found.modal_new);
        new(&mut modal, &SharedString::new(prompt.title));
        modal.put(found.layout.subtitle, SharedString::new(prompt.description));
        modal.put(found.layout.on_close, CLOSE.boxed());
        let child: unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut Div) -> *mut Scratch =
            std::mem::transmute(found.modal_child_div);
        let mut filled = Scratch::new();
        child(&mut filled, &mut modal, &mut body);
        let footer: unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut Button) -> *mut Scratch =
            std::mem::transmute(found.modal_footer_button);
        let mut modal = Scratch::new();
        footer(&mut modal, &mut filled, &mut save);
        let into_any: unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement =
            std::mem::transmute(found.modal_into_any);
        let mut element = AnyElement::empty();
        into_any(&mut element, &mut modal);
        ui::backdrop(&mut element, &CARD, &SCRIM)
    }
}

/// The text field, given the prompt's value when the dialog opens.
unsafe fn input(
    symbols: &Symbols,
    prompt: &Prompt,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<AnyElement> {
    let fields = &symbols.fields;
    if window.is_null() || app.is_null() {
        return None;
    }
    // SAFETY: on the render thread with the live window and app. The entity
    // is kept for good, so it stays in the app's map.
    unsafe {
        let field = FIELD.get().unwrap_or_else(|| {
            let new: unsafe extern "C" fn(*mut Entity, *mut c_void, *mut c_void) -> *mut Entity =
                std::mem::transmute(fields.cx_new_single);
            let mut field = Entity {
                id: (0, 0),
                rest: [0; 3],
            };
            new(&mut field, app, window);
            FIELD.set(Some(field));
            field
        });
        if FILL.replace(false) {
            fill(fields, &field, &prompt.value, window, app);
        }
        let mut input = Scratch::new();
        let new: unsafe extern "C" fn(*mut Scratch, *const Entity) -> *mut Scratch =
            std::mem::transmute(fields.text_input_new);
        new(&mut input, &field);
        if let Placeholders::Elements { text_input, .. } = fields.layout.placeholders {
            input.put(text_input, SharedString::new(prompt.placeholder));
        }
        let into_any: unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement =
            std::mem::transmute(fields.text_input_into_any);
        let mut element = AnyElement::empty();
        into_any(&mut element, &mut input);
        Some(element)
    }
}

/// What [`set_value`] gives the field.
#[repr(C)]
struct Fill<'a> {
    fields: &'a TextFields,
    field: *const Entity,
    text: *const RawString,
    window: *mut c_void,
}

unsafe fn fill(
    fields: &TextFields,
    field: &Entity,
    text: &str,
    window: *mut c_void,
    app: *mut c_void,
) {
    const NAME: &str = "FieldState";
    static VTABLE: OnceLock<[usize; 6]> = OnceLock::new();
    let call = set_value as *const () as usize;
    let vtable = VTABLE.get_or_init(|| [0, size_of::<Fill<'_>>(), 8, call, call, call]);
    let text = RawString {
        cap: text.len(),
        ptr: text.as_ptr(),
        len: text.len(),
    };
    let mut fill = Fill {
        fields,
        field,
        text: &raw const text,
        window,
    };
    // SAFETY: leases the field and calls `set_value` before it returns.
    unsafe {
        let update: unsafe extern "C" fn(
            *mut c_void,
            *const Entity,
            *const u8,
            usize,
            *mut Fill<'_>,
            *const [usize; 6],
        ) = std::mem::transmute(fields.update_entity_dyn);
        update(app, field, NAME.as_ptr(), NAME.len(), &mut fill, vtable);
    }
}

/// The closure `update_entity_dyn` calls with the leased field and the app.
unsafe extern "C" fn set_value(
    fill: *const Fill<'_>,
    state: *mut c_void,
    _any: *const c_void,
    app: *mut c_void,
) {
    unsafe {
        let fill = &*fill;
        let fields = fill.fields;
        let mut cx = Context {
            app,
            weak: Entity {
                id: (0, 0),
                rest: [0; 3],
            },
        };
        let downgrade: unsafe extern "C" fn(*mut Entity, *const Entity) -> *mut Entity =
            std::mem::transmute(fields.entity_downgrade);
        downgrade(&mut cx.weak, fill.field);
        match fields.set_value_arg {
            ValueArg::Borrowed => {
                let set: unsafe extern "C" fn(
                    *mut c_void,
                    *const RawString,
                    *mut c_void,
                    *mut Context,
                ) = std::mem::transmute(fields.set_value);
                set(state, fill.text, fill.window, &mut cx);
            }
            ValueArg::Windowless => {
                let set: unsafe extern "C" fn(*mut c_void, *const RawString, *mut Context) =
                    std::mem::transmute(fields.set_value);
                set(state, fill.text, &mut cx);
            }
            ValueArg::Promoted => {
                let set: unsafe extern "C" fn(
                    *mut c_void,
                    *const u8,
                    usize,
                    *mut c_void,
                    *mut Context,
                ) = std::mem::transmute(fields.set_value);
                set(
                    state,
                    (*fill.text).ptr,
                    (*fill.text).len,
                    fill.window,
                    &mut cx,
                );
            }
        }
        let drop_weak: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(fields.weak_drop);
        drop_weak((&raw mut cx.weak).byte_add(fields.layout.weak_ptr).cast());
    }
}

/// The field's text, from a listener's live `app`.
unsafe fn text(fields: &TextFields, app: *mut c_void) -> Option<String> {
    let field = FIELD.get()?;
    if app.is_null() {
        return None;
    }
    // SAFETY: the kept entity is in this app's map. A `SharedString` opens with
    // a tag: its inline length, static, or an `Arc<str>` we now own a count of.
    unsafe {
        let get: unsafe extern "C" fn(*mut c_void, u32, u32) -> *mut c_void =
            std::mem::transmute(fields.entity_map_get);
        let state = get(
            app.byte_add(fields.layout.app_entities),
            field.id.0,
            field.id.1,
        );
        if state.is_null() {
            return None;
        }
        let text_get: unsafe extern "C" fn(*mut [usize; 3], *const c_void, *mut c_void) =
            std::mem::transmute(fields.text_get);
        let mut string = [0_usize; 3];
        text_get(&mut string, state, app);
        let tag = string[0].to_le_bytes()[0];
        let bytes = match tag {
            0..=0x17 => {
                std::slice::from_raw_parts((&raw const string).cast::<u8>().add(1), tag.into())
            }
            0x18 => std::slice::from_raw_parts(string[1] as *const u8, string[2]),
            0x19 => std::slice::from_raw_parts((string[1] as *const u8).add(16), string[2]),
            _ => return None,
        };
        let text = String::from_utf8_lossy(bytes).into_owned();
        if tag == 0x19 && (*(string[1] as *const AtomicUsize)).fetch_sub(1, Ordering::Release) == 1
        {
            fence(Ordering::Acquire);
            let drop_slow: unsafe extern "C" fn(*mut usize) =
                std::mem::transmute(fields.arc_drop_slow);
            drop_slow(&raw mut string[1]);
        }
        Some(text)
    }
}

/// Has Escape close the dialog before the settings, for this frame.
unsafe fn on_escape(symbols: &Symbols, window: *mut c_void, app: *mut c_void) {
    const NAME: &str = "waveycord-prompt";
    let Some(escape) = &symbols.escape else {
        return;
    };
    let mut config = Scratch::new();
    let closure = Scratch::new();
    // SAFETY: Discord's builder fills the config and copies the closure, which
    // ours never reads, into an `Rc`. Both buffers are larger than either.
    unsafe {
        let build: unsafe extern "C" fn(*mut Scratch, *const u8, usize, u8, *const Scratch) =
            std::mem::transmute(escape.stack.build);
        build(
            &mut config,
            NAME.as_ptr(),
            NAME.len(),
            escape.stack.kind,
            &closure,
        );
        let words = config.0.as_mut_ptr().cast::<usize>();
        let slot =
            (0..config.0.len() / 8).find(|&at| words.add(at).read() == escape.stack.on_dismiss);
        // Without the slot nothing registers, and Escape closes the settings.
        let Some(slot) = slot else { return };
        words.add(slot).write((&raw const escape.vtable).addr());
        let register: unsafe extern "C" fn(*mut Scratch, *mut c_void, *mut c_void) =
            std::mem::transmute(escape.stack.register);
        register(&mut config, window, app);
    }
}

unsafe extern "C" fn escape(_data: *const c_void, _window: *mut c_void, app: *mut c_void) {
    unsafe { dismiss(app) };
}

/// The modal's close button, `call(self, window, app)`.
unsafe extern "C" fn close(
    _data: *const c_void,
    _window: *mut c_void,
    app: *mut c_void,
    _unused: *mut c_void,
) {
    unsafe { dismiss(app) };
}

/// The Save button, `call(self, event, window, app)`.
unsafe extern "C" fn save(
    _data: *const c_void,
    _event: *mut c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    let Some(text) = SYMBOLS
        .get()
        .and_then(|symbols| unsafe { text(&symbols.fields, app) })
    else {
        return;
    };
    let save = OPEN.with_borrow(|prompt| prompt.as_ref().map(|prompt| prompt.save));
    unsafe {
        dismiss(app);
        if let Some(save) = save {
            save(&text, &App::new(app));
        }
    }
}

unsafe extern "C" fn card_press(
    _data: usize,
    _event: *const u8,
    phase: u8,
    hitbox: *const c_void,
    window: *mut c_void,
    _app: *mut c_void,
) {
    if unsafe { ui::pressed(phase, hitbox, window) } {
        ON_CARD.set(true);
    }
}

/// Keeps presses from what lies below, and closes on one beside the dialog. The
/// dialog is in front, so it hears of a press first.
unsafe extern "C" fn scrim_press(
    _data: usize,
    _event: *const u8,
    phase: u8,
    hitbox: *const c_void,
    window: *mut c_void,
    app: *mut c_void,
) {
    if phase != 0 {
        ON_CARD.set(false);
        return;
    }
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    if app.is_null() || !unsafe { ui::pressed(phase, hitbox, window) } {
        return;
    }
    unsafe {
        app.byte_add(symbols.modal.dismiss.propagate_event)
            .cast::<u8>()
            .write(0);
        if !ON_CARD.replace(false) {
            dismiss(app);
        }
    }
}
