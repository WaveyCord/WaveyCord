//! Message row accessories and row background highlights.
use crate::{
    api::{
        App,
        messages::{Accessory, Place},
        theme,
    },
    engine::patch::fn_at,
    style::ALIGN_CENTER,
    ui::{
        boxes::{AnyElement, column, element, painted, push, push_any, styled},
        buttons::{Label, icon, text_button},
        kit,
        strings::keep,
        symbols::{AnyFn, SYMBOLS},
        wording::{muted, words},
    },
};
use std::{ffi::c_void, rc::Rc};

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
        fn_at::<AnyFn>(symbols.div_into_any)(row, &mut root);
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
        fn_at::<AnyFn>(symbols.div_into_any)(row, &mut root);
    }
}
