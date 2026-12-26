//! What goes in and around the rows of messages.
use super::{
    boxes::{AnyElement, Div, column, element, painted, push, push_any, styled},
    buttons::{Label, Look, dressed, holding, icon, icon_button, text_button},
    kit,
    strings::{SharedString, keep},
    symbols::{AnyFn, SYMBOLS, TOOLTIP, scale},
    wording::{muted, words},
};
use crate::{
    api::{
        App, composer,
        decorations::Sign,
        messages::{Accessory, Place},
        rail, theme,
    },
    engine::find::ui::{self as layout, Ui as Symbols},
    style::{ALIGN_CENTER, Style},
};
use std::{
    ffi::c_void,
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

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

/// Puts `signs` after the element in `slot`. `key` tells these from the same ones elsewhere.
///
/// # Safety
/// `slot` holds a live element that was just made.
pub unsafe fn signs_after(slot: *mut AnyElement, signs: &[Sign], key: u64) {
    unsafe { signs_by(slot, signs, key, false) };
}

/// Puts `signs` before the element in `slot`, or there by themselves if it is empty.
///
/// # Safety
/// `slot` holds a live element that was just made, or zeros.
pub unsafe fn signs_before(slot: *mut AnyElement, signs: &[Sign], key: u64) {
    unsafe { signs_by(slot, signs, key, true) };
}

/// How far apart signs are, and from the start, in pixels before the zoom. A profile's row
/// of badges has the same between them, and as much ahead of the first.
const GAP: f32 = 2.0;
const ROW_START: f32 = 2.0;
/// How far a tooltip is from what it is of, as where Discord has something to hover.
const AWAY: f32 = 8.0;

unsafe fn signs_by(slot: *mut AnyElement, signs: &[Sign], key: u64, before: bool) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    // SAFETY: as for this function, on the render thread.
    let gap = GAP * unsafe { scale() };
    let mut group = styled(style, element(symbols), |pen| {
        pen.gap_pixels(gap);
        pen.align_items(ALIGN_CENTER);
        pen.no_shrink();
    });
    let mut shown = Vec::new();
    for sign in signs {
        // SAFETY: something of Discord's was just drawn, so its colors are there.
        let color = unsafe { theme::color(sign.color) };
        let made = color.and_then(|color| icon(symbols, sign.icon, sign.size, color));
        match made {
            Some(mut made) => {
                unsafe { push_any(symbols, &mut group, &raw mut made) };
                shown.push(*sign);
            }
            None => missing(sign, color),
        }
    }
    if !shown.is_empty() {
        group = push(symbols, group, labels(symbols, style, &shown, key, 0.0));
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

/// Tells the terminal once why a sign is not drawn.
fn missing(sign: &Sign, color: Option<u32>) {
    static TOLD: AtomicBool = AtomicBool::new(false);
    if !TOLD.swap(true, Ordering::Relaxed) {
        let (what, name) = match color {
            Some(_) => ("icon", sign.icon),
            None => ("color", sign.color),
        };
        eprintln!("[waveycord] An icon is not drawn: there is no {what} {name}.");
    }
}

/// Gives the first things in the row in `slot` the labels of `signs`, which they are.
///
/// # Safety
/// `slot` holds a live element that was just made.
pub unsafe fn label_first(slot: *mut AnyElement, signs: &[Sign], key: u64) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    let over = labels(symbols, style, signs, key, ROW_START);
    let mut root = element(symbols);
    unsafe {
        let mut theirs = std::mem::ManuallyDrop::new(slot.read());
        push_any(symbols, &mut root, &raw mut *theirs);
        root = push(symbols, root, over);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut root);
    }
}

/// Places with the labels of `signs`, over the first things in what this goes in. What is
/// drawn stays out of them, so it shows whatever becomes of its label. The first is `start`
/// away from the parent's left.
fn labels(symbols: &Symbols, style: &Style, signs: &[Sign], key: u64, start: f32) -> Div {
    // SAFETY: only called while Discord draws.
    let scale = unsafe { scale() };
    let mut over = styled(style, element(symbols), |pen| {
        pen.over_left();
        pen.padding_left_pixels(start * scale);
        pen.gap_pixels(GAP * scale);
        pen.align_items(ALIGN_CENTER);
    });
    for sign in signs {
        let place = styled(style, element(symbols), |pen| {
            pen.square_pixels(sign.size * scale);
            pen.no_shrink();
        });
        over = push(symbols, over, labelled(place, sign, key));
    }
    over
}

/// `div` with Discord's tooltip, which has what `sign` says.
fn labelled(mut div: Div, sign: &Sign, key: u64) -> Div {
    type IdFn = unsafe extern "C" fn(*mut Div, *mut Div, *const NumberedId) -> *mut Div;
    type AttachFn =
        unsafe extern "C" fn(*mut Room, *mut Div, *const SharedString, f32) -> *mut Room;
    /// Room for an element, after what else it is given back with.
    #[repr(C, align(16))]
    struct Room([u8; 0x400]);
    /// An id of a number and a name, by its kind.
    #[repr(C)]
    struct NumberedId {
        kind: u8,
        number: u64,
        name: SharedString,
    }
    const NUMBERED: u8 = 5;
    const {
        assert!(size_of::<NumberedId>() == 0x28);
    }
    let Some(tooltip) = TOOLTIP.get().filter(|_| !sign.label.is_empty()) else {
        return div;
    };
    if tooltip.element + size_of::<Div>() > size_of::<Room>() {
        return div;
    }
    let id = NumberedId {
        kind: NUMBERED,
        number: key,
        name: SharedString::new(sign.icon),
    };
    let mut named = Div([0; layout::DIV]);
    let mut out = Room([0; 0x400]);
    // SAFETY: Discord's own builders, each of which takes over the live element, into
    // buffers larger than what they give. What comes with the element has only the
    // label, a static text that owns nothing.
    unsafe {
        std::mem::transmute::<usize, IdFn>(tooltip.with_id)(&mut named, &mut div, &id);
        std::mem::transmute::<usize, AttachFn>(tooltip.attach)(
            &mut out,
            &mut named,
            &SharedString::new(sign.label),
            AWAY,
        );
        // It is not where a `Div` of ours would be aligned to.
        out.0
            .as_ptr()
            .add(tooltip.element)
            .cast::<Div>()
            .read_unaligned()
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
