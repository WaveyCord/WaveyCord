//! Asks for text in Discord's own modal, with its text field and button, over User
//! Settings.
use super::{
    App,
    messages::{self, ViewId},
};
use crate::engine::{
    find::modal::{Escape as Stack, Field, Modals},
    hook,
};
use crate::guard;
use crate::ui::{self, AnyElement, Button, Div, Handler, PressVtable, SharedString};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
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
    /// What the field starts with.
    pub value: String,
    /// Takes the text once Save is pressed.
    pub save: Save,
}

pub type Save = Box<dyn Fn(&str, &App)>;

struct Symbols {
    found: Modals,
    /// The methods of what Escape runs: like those of Discord's own closure, but
    /// with our call and nothing to drop.
    escape: Option<[usize; 6]>,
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
    /// The fields on our page, likewise, by their names.
    static FIELDS: RefCell<HashMap<String, Entity>> = RefCell::default();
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
    LAYER.get().is_some() && guard::allowed(guard::Part::Modal)
}

pub(super) fn install(found: Modals) -> Result<(), String> {
    let escape = found.escape.as_ref().map(|stack| {
        let call = escape as *const () as usize;
        let methods = std::ptr::with_exposed_provenance::<[usize; 3]>(stack.methods);
        // SAFETY: the table that was found, in the mapped program.
        let [_, size, align] = unsafe { methods.read() };
        [0, size, align, call, call, call]
    });
    let layer = found.layer;
    let _ = SYMBOLS.set(Symbols { found, escape });
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // layer's render does.
    unsafe {
        let original = hook::entry(layer, layer_detour as *const () as usize)?;
        let _ = LAYER.set(std::mem::transmute::<usize, LayerFn>(original));
    }
    Ok(())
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
                guard::acting(guard::Part::Modal);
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
    let found = &symbols.found;
    let mut input = unsafe { input(symbols, prompt, window, app)? };
    let mut save = ui::button("waveycord-prompt-save", "Save", &SAVE)?;
    let mut body = ui::full_column()?;
    ui::push_child(&mut body, &mut input);
    let mut modal = Scratch::new();
    // SAFETY: Discord's own builders in the order it calls them, each moving
    // its arguments into buffers larger than its types.
    unsafe {
        let new: unsafe extern "C" fn(*mut Scratch, *const SharedString) -> *mut Scratch =
            std::mem::transmute(found.new);
        new(&mut modal, &SharedString::new(prompt.title));
        modal.put(found.subtitle, SharedString::new(prompt.description));
        modal.put(found.on_close, CLOSE.boxed());
        let child: unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut Div) -> *mut Scratch =
            std::mem::transmute(found.child);
        let mut filled = Scratch::new();
        child(&mut filled, &mut modal, &mut body);
        let footer: unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut Button) -> *mut Scratch =
            std::mem::transmute(found.footer);
        let mut modal = Scratch::new();
        footer(&mut modal, &mut filled, &mut save);
        let into_any: unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement =
            std::mem::transmute(found.into_any);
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
    let found = &symbols.found.field;
    unsafe {
        let field = field(found, &FIELD, window, app)?;
        if FILL.replace(false) {
            fill(found, &field, &prompt.value, app);
        }
        Some(show(found, &field))
    }
}

/// The text field that is kept as `name`, and what is typed in it. It starts with
/// `value`.
///
/// # Safety
/// `window` and `app` are null or live, on the render thread.
pub unsafe fn kept_field(
    name: &str,
    value: &str,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<(AnyElement, String)> {
    let found = &SYMBOLS.get()?.found.field;
    let known = FIELDS.with_borrow(|fields| fields.get(name).copied());
    unsafe {
        let field = match known {
            Some(field) => field,
            None => {
                let field = make_field(found, window, app)?;
                FIELDS.with_borrow_mut(|fields| fields.insert(name.to_owned(), field));
                fill(found, &field, value, app);
                field
            }
        };
        let typed = text(found, field, app)?;
        Some((show(found, &field), typed))
    }
}

/// Puts `value` in the field that is kept as `name`, if there is one yet.
///
/// # Safety
/// `app` is null or live, on the render thread.
pub unsafe fn refill(name: &str, value: &str, app: *mut c_void) {
    let field = FIELDS.with_borrow(|fields| fields.get(name).copied());
    if let (Some(field), Some(symbols), false) = (field, SYMBOLS.get(), app.is_null()) {
        unsafe { fill(&symbols.found.field, &field, value, app) };
    }
}

/// The field kept in `slot`, made the first time. It is kept for good, so it stays
/// in the app's map.
unsafe fn field(
    found: &Field,
    slot: &'static std::thread::LocalKey<Cell<Option<Entity>>>,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Entity> {
    if let Some(field) = slot.get() {
        return Some(field);
    }
    let field = unsafe { make_field(found, window, app)? };
    slot.set(Some(field));
    Some(field)
}

unsafe fn make_field(found: &Field, window: *mut c_void, app: *mut c_void) -> Option<Entity> {
    if window.is_null() || app.is_null() {
        return None;
    }
    let mut field = Entity {
        id: (0, 0),
        rest: [0; 3],
    };
    // SAFETY: on the render thread with the live window and app.
    unsafe {
        let new: unsafe extern "C" fn(*mut Entity, *mut c_void, *mut c_void) -> *mut Entity =
            std::mem::transmute(found.new);
        new(&mut field, app, window);
    }
    Some(field)
}

/// `field` as an element.
unsafe fn show(found: &Field, field: &Entity) -> AnyElement {
    let mut input = Scratch::new();
    let mut element = AnyElement::empty();
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        let new: unsafe extern "C" fn(*mut Scratch, *const Entity) -> *mut Scratch =
            std::mem::transmute(found.input);
        new(&mut input, field);
        let into_any: unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement =
            std::mem::transmute(found.into_any);
        into_any(&mut element, &mut input);
    }
    element
}

/// What [`set_value`] gives the field.
#[repr(C)]
struct Fill<'a> {
    fields: &'a Field,
    field: *const Entity,
    text: *const RawString,
}

unsafe fn fill(fields: &Field, field: &Entity, text: &str, app: *mut c_void) {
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
        ) = std::mem::transmute(fields.update);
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
            std::mem::transmute(fields.downgrade);
        downgrade(&mut cx.weak, fill.field);
        let set: unsafe extern "C" fn(*mut c_void, *const RawString, *mut Context) =
            std::mem::transmute(fields.set);
        set(state, fill.text, &mut cx);
        let drop_weak: unsafe extern "C" fn(*mut c_void) = std::mem::transmute(fields.drop_weak);
        drop_weak((&raw mut cx.weak).byte_add(size_of::<usize>()).cast());
    }
}

/// The field's text, from a listener's live `app`.
unsafe fn text(fields: &Field, field: Entity, app: *mut c_void) -> Option<String> {
    if app.is_null() {
        return None;
    }
    // SAFETY: the kept entity is in this app's map. A `SharedString` opens with
    // a tag: its inline length, static, or an `Arc<str>` we now own a count of.
    unsafe {
        let get: unsafe extern "C" fn(*mut c_void, u32, u32) -> *mut c_void =
            std::mem::transmute(fields.state);
        let state = get(app.byte_add(fields.entities), field.id.0, field.id.1);
        if state.is_null() {
            return None;
        }
        let text_get: unsafe extern "C" fn(*mut [usize; 3], *const c_void, *mut c_void) =
            std::mem::transmute(fields.get);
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
            let drop_slow: unsafe extern "C" fn(*mut usize) = std::mem::transmute(fields.free_text);
            drop_slow(&raw mut string[1]);
        }
        Some(text)
    }
}

/// Has Escape close the dialog before the settings, for this frame.
unsafe fn on_escape(symbols: &Symbols, window: *mut c_void, app: *mut c_void) {
    const NAME: &str = "waveycord-prompt";
    let (Some(stack), Some(methods)): (Option<&Stack>, _) =
        (symbols.found.escape.as_ref(), &symbols.escape)
    else {
        return;
    };
    let mut config = Scratch::new();
    let closure = Scratch::new();
    // SAFETY: Discord's builder fills the config and copies the closure, which
    // ours never reads, into an `Rc`. Both buffers are larger than either.
    unsafe {
        let build: unsafe extern "C" fn(*mut Scratch, *const u8, usize, u8, *const Scratch) =
            std::mem::transmute(stack.entry);
        build(&mut config, NAME.as_ptr(), NAME.len(), stack.kind, &closure);
        let words = config.0.as_mut_ptr().cast::<usize>();
        let slot = (0..config.0.len() / 8).find(|&at| words.add(at).read() == stack.methods);
        // Without the slot nothing registers, and Escape closes the settings.
        let Some(slot) = slot else { return };
        words.add(slot).write((&raw const *methods).addr());
        let register: unsafe extern "C" fn(*mut Scratch, *mut c_void, *mut c_void) =
            std::mem::transmute(stack.join);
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
        .and_then(|symbols| unsafe { text(&symbols.found.field, FIELD.get()?, app) })
    else {
        return;
    };
    let Some(prompt) = OPEN.take() else {
        return;
    };
    unsafe {
        (prompt.save)(&text, &App::new(app));
        messages::redraw(VIEW.get(), app);
        ui::redraw(app);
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
        app.byte_add(symbols.found.propagate).cast::<u8>().write(0);
        if !ON_CARD.replace(false) {
            dismiss(app);
        }
    }
}
