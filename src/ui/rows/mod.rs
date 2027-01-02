//! What goes in and around the rows of messages.
mod accessory;
mod signs;

use super::{
    boxes::{AnyElement, column, element, push, push_any, styled},
    buttons::{Label, Look, dressed, holding, icon_button, text_button},
    kit,
    symbols::{AnyFn, SYMBOLS},
    wording::muted,
};
use crate::{
    api::{App, composer, rail, theme},
    engine::patch::fn_at,
    style::ALIGN_CENTER,
};
pub use accessory::{accessory, behind};
pub use signs::{label_first, signs_after, signs_before};
use std::rc::Rc;

/// Puts `buttons` below the element in `slot`.
///
/// # Safety
/// `slot` holds a live element that was just made.
pub unsafe fn below(slot: *mut AnyElement, buttons: &[rail::Button]) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    let mut all = styled(style, column(symbols), |pen| {
        pen.gap(0.25);
        pen.align_items(ALIGN_CENTER);
    });
    unsafe {
        let mut theirs = slot.read();
        push_any(symbols, &mut all, &raw mut theirs);
        for button in buttons {
            let click = button.click;
            let handler = kit::handler(kit::action(button.id, Rc::new(click)));
            let look = theme::color(button.color).map_or(Label::Link, Label::Small);
            if let Some(mut made) = text_button(symbols, button.id, button.label, look, handler) {
                push_any(symbols, &mut all, &raw mut made);
            }
        }
        fn_at::<AnyFn>(symbols.div_into_any)(slot.cast(), &mut all);
    }
}

/// Puts `buttons` before the element in `slot`, in a row. `clicked` is given what
/// each does.
///
/// # Safety
/// `slot` holds a live rendered element, on the render thread.
pub unsafe fn beside(
    slot: *mut AnyElement,
    buttons: &[(composer::Button, composer::Look)],
    clicked: fn(fn(&App), &App),
) {
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(style) = &symbols.style else {
        return;
    };
    let mut row = styled(style, element(symbols), |pen| pen.align_items(ALIGN_CENTER));
    for (button, look) in buttons {
        let click = button.click;
        let at = kit::action(button.id, Rc::new(move |app: &App| clicked(click, app)));
        let Some(made) = icon_button(button.id, look.icon, look.label, kit::handler(at)) else {
            continue;
        };
        let looks = symbols
            .controls
            .as_ref()
            .and_then(|controls| controls.looks.as_ref());
        let made = match looks {
            Some(looks) if look.on => dressed(looks, made, Look::Primary),
            _ => made,
        };
        if let Some(status) = look.status {
            row = push(symbols, row, muted(symbols, status));
        }
        if let Some(made) = holding(symbols, style, made) {
            row = push(symbols, row, made);
        }
    }
    unsafe {
        let mut theirs = slot.read();
        push_any(symbols, &mut row, &raw mut theirs);
        fn_at::<AnyFn>(symbols.div_into_any)(slot.cast(), &mut row);
    }
}
