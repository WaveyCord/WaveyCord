//! The dialog and what is behind it.
use super::{
    LAYER, Prompt, SYMBOLS, Scratch, Symbols,
    field::{Entity, ON_CARD, OPEN, VIEW, input},
    keys::{CLOSE, SAVE, dismiss, on_escape},
};
use crate::{
    api::messages,
    engine::find::modal::Field,
    guard,
    ui::{self, AnyElement, Button, Div, PressVtable, SharedString},
};
use std::ffi::c_void;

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

pub(super) unsafe fn dialog(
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

/// `field` as an element.
pub(super) unsafe fn show(found: &Field, field: &Entity) -> AnyElement {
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
        app.byte_add(symbols.found.propagate).cast::<u8>().write(0);
        if !ON_CARD.replace(false) {
            dismiss(app);
        }
    }
}
