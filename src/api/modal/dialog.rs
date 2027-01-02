//! The dialog and what is behind it.
use super::{
    LAYER, Modals, Prompt, SYMBOLS, Scratch,
    field::{Entity, ON_CARD, OPEN, VIEW, input},
    keys::{CLOSE, DIALOG, SAVE, dismiss},
};
use crate::{
    api::messages,
    engine::find::modal::Field,
    guard,
    ui::{self, AnyElement, Button, Div, PressVtable, SharedString, kit},
};
use std::{ffi::c_void, sync::OnceLock};

pub(super) static CARD: PressVtable = PressVtable::new(card_press);

pub(super) static SCRIM: PressVtable = PressVtable::new(scrim_press);

/// Draws the dialog over the settings.
pub(super) unsafe extern "C" fn layer_detour(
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
            let asked = OPEN.with_borrow(|prompt| ask(symbols, prompt.as_ref()?, window, app));
            let dialog = asked.or_else(|| {
                let (sheet, body) = kit::opened(window, app)?;
                modal(symbols, sheet.title, sheet.about, body, None)
            });
            if let Some(dialog) = dialog {
                guard::acting(guard::Part::Modal);
                ui::cover(out, dialog);
                DIALOG.join(window, app);
            }
        }
    }
    result
}

/// Asks for what `prompt` says, over a button that saves it.
unsafe fn ask(
    symbols: &Modals,
    prompt: &Prompt,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Div> {
    let mut input = unsafe { input(symbols, prompt, window, app)? };
    let save = ui::button("waveycord-prompt-save", "Save", &SAVE)?;
    let mut body = ui::full_column()?;
    ui::push_child(&mut body, &mut input);
    unsafe { modal(symbols, prompt.title, prompt.description, body, Some(save)) }
}

/// Discord's modal around `body`, which scrolls in it once there is much.
unsafe fn modal(
    found: &Modals,
    title: &'static str,
    subtitle: &'static str,
    mut body: Div,
    button: Option<Button>,
) -> Option<Div> {
    let mut empty = Scratch::new();
    let mut modal = Scratch::new();
    let mut element = AnyElement::empty();
    // SAFETY: Discord's own builders in the order it calls them, each moving
    // its arguments into buffers larger than its types.
    unsafe {
        let new = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut Scratch, *const SharedString) -> *mut Scratch,
        >(found.new);
        new(&mut empty, &SharedString::new(title));
        if !subtitle.is_empty() {
            empty.put(found.subtitle, SharedString::new(subtitle));
        }
        empty.put(found.on_close, CLOSE.boxed());
        let child = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut Div) -> *mut Scratch,
        >(found.child);
        child(&mut modal, &mut empty, &mut body);
        if let Some(mut button) = button {
            let footer = crate::engine::patch::fn_at::<
                unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut Button) -> *mut Scratch,
            >(found.footer);
            let mut filled = modal;
            modal = Scratch::new();
            footer(&mut modal, &mut filled, &mut button);
        }
        let into_any = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement,
        >(found.into_any);
        into_any(&mut element, &mut modal);
    }
    ui::backdrop(&mut element, &CARD, &SCRIM)
}

/// How to have a field be small, and screen readers know what it is for.
#[derive(Clone, Copy)]
pub struct Small {
    /// What makes the fields that this is for.
    pub new: usize,
    pub size: usize,
    pub named: usize,
}

static SMALL: OnceLock<Small> = OnceLock::new();

pub fn small_fields(small: Small) {
    let _ = SMALL.set(small);
}

/// `field` as an element. With a `name` for screen readers, it is a small one.
pub(super) unsafe fn show(found: &Field, field: &Entity, name: Option<&'static str>) -> AnyElement {
    let (mut input, mut named) = (Scratch::new(), Scratch::new());
    let mut element = AnyElement::empty();
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        let new = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut Scratch, *const Entity) -> *mut Scratch,
        >(found.input);
        new(&mut input, field);
        let small = SMALL.get().filter(|small| small.new == found.input);
        if let (Some(small), Some(name)) = (small, name) {
            (&raw mut input).cast::<u8>().add(small.size).write(0);
            let mut text = SharedString::new(name);
            let say = crate::engine::patch::fn_at::<
                unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut SharedString) -> *mut Scratch,
            >(small.named);
            say(&mut named, &mut input, &mut text);
            std::mem::swap(&mut named, &mut input);
        }
        let into_any = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement,
        >(found.into_any);
        into_any(&mut element, &mut input);
    }
    element
}

pub(super) unsafe extern "C" fn card_press(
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
pub(super) unsafe extern "C" fn scrim_press(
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
        app.byte_add(symbols.propagate).cast::<u8>().write(0);
        if !ON_CARD.replace(false) {
            dismiss(app);
        }
    }
}
