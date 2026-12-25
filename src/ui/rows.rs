//! What goes in and around the rows of messages.
use super::{
    boxes::{AnyElement, column, element, painted, push, push_any, styled},
    buttons::{Label, Look, dressed, holding, icon, icon_button, text_button},
    kit,
    strings::keep,
    symbols::{AnyFn, SYMBOLS},
    wording::{muted, words},
};
use crate::{
    api::{
        App, composer,
        decorations::Sign,
        messages::{Accessory, Place},
        rail, theme,
    },
    style::ALIGN_CENTER,
};
use std::{ffi::c_void, rc::Rc};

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
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut all);
    }
}

/// Puts `signs` after the element in `slot`.
///
/// # Safety
/// `slot` holds a live element that was just made.
pub unsafe fn signs_after(slot: *mut AnyElement, signs: &[Sign]) {
    unsafe { signs_by(slot, signs, false) };
}

/// Puts `signs` before the element in `slot`, or there by themselves if it is empty.
///
/// # Safety
/// `slot` holds a live element that was just made, or zeros.
pub unsafe fn signs_before(slot: *mut AnyElement, signs: &[Sign]) {
    unsafe { signs_by(slot, signs, true) };
}

unsafe fn signs_by(slot: *mut AnyElement, signs: &[Sign], before: bool) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    let mut group = styled(style, element(symbols), |pen| {
        pen.gap(0.125);
        pen.align_items(ALIGN_CENTER);
        pen.no_shrink();
    });
    let made = signs.iter().filter_map(|sign| unsafe {
        icon(symbols, sign.icon, sign.size, theme::color(sign.color)?)
    });
    for mut made in made.collect::<Vec<_>>() {
        unsafe { push_any(symbols, &mut group, &raw mut made) };
    }
    let mut row = styled(style, element(symbols), |pen| {
        pen.gap(0.25);
        pen.align_items(ALIGN_CENTER);
    });
    unsafe {
        let any = slot.cast::<usize>().read() != 0;
        let mut theirs = std::mem::ManuallyDrop::new(slot.read());
        if before {
            row = push(symbols, row, group);
            if any {
                push_any(symbols, &mut row, &raw mut *theirs);
            }
        } else {
            push_any(symbols, &mut row, &raw mut *theirs);
            row = push(symbols, row, group);
        }
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut row);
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
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut row);
    }
}

/// Puts `note` at its place of the message row in `row`: Mana's muted text, italic
/// where it is all that is left of the message.
///
/// # Safety
/// `row` is a live rendered `AnyElement`, on Discord's render thread.
pub unsafe fn accessory(row: *mut c_void, message: u64, note: &Accessory) {
    /// A line of a message's text.
    const LINE: f32 = 1.375;
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(style) = &symbols.style else {
        return;
    };
    let mut lines = styled(style, column(symbols), |pen| {
        // Lines the note up with the message's text, which ends before the edge.
        pen.padding_left(4.5);
        pen.padding_right(3.0);
        match note.place {
            Place::Below => {}
            Place::Apart => pen.padding_top(0.5),
            Place::Within => pen.over_bottom(),
        }
        if note.italic {
            pen.italic();
        }
    });
    // SAFETY: the message above was just drawn.
    let sign = note.icon.and_then(|name| unsafe {
        let color = theme::color("text-muted")?;
        icon(symbols, name, 16.0, color)
    });
    lines = match sign {
        Some(mut sign) => {
            let mut line = styled(style, element(symbols), |pen| pen.gap(0.25));
            // As tall as a line, to be in the middle of the first one.
            let mut holder = styled(style, element(symbols), |pen| {
                pen.no_shrink();
                pen.align_items(ALIGN_CENTER);
                pen.tall(LINE);
            });
            unsafe { push_any(symbols, &mut holder, &raw mut sign) };
            line = push(symbols, line, holder);
            line = push(symbols, line, words(symbols, false, note.text));
            push(symbols, lines, line)
        }
        None => push(symbols, lines, words(symbols, false, note.text)),
    };
    if let Some(link) = &note.link {
        let press = link.press;
        let run = Rc::new(move |app: &App| press(message, app));
        let id = keep(&format!("waveycord-{}-{message}", link.label));
        let handler = kit::handler(kit::action(id, run));
        if let Some(mut pressed) = text_button(symbols, id, link.label, Label::Link, handler) {
            let mut line = styled(style, element(symbols), |pen| pen.align_items(ALIGN_CENTER));
            line = push(symbols, line, muted(symbols, link.around[0]));
            unsafe { push_any(symbols, &mut line, &raw mut pressed) };
            line = push(symbols, line, muted(symbols, link.around[1]));
            lines = push(symbols, lines, line);
        }
    }
    let mut root = column(symbols);
    if note.place == Place::Within {
        root = styled(style, root, |pen| pen.least_height(LINE));
    }
    unsafe {
        // Moves the row into the column, which takes its place.
        let mut drawn = row.cast::<AnyElement>().read();
        push_any(symbols, &mut root, &raw mut drawn);
        root = push(symbols, root, lines);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(row, &mut root);
    }
}

/// Lays `color`, as `0xRRGGBBAA`, behind the message row in `row`.
///
/// # Safety
/// As for [`accessory`].
pub unsafe fn behind(row: *mut c_void, color: u32) {
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(paint) = &symbols.paint else {
        return;
    };
    let mut root = painted(paint.background, column(symbols), color);
    unsafe {
        // Moves the row into the column, which takes its place.
        let mut drawn = row.cast::<AnyElement>().read();
        push_any(symbols, &mut root, &raw mut drawn);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(row, &mut root);
    }
}
