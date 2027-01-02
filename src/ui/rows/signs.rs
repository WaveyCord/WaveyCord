//! Icon strips and tooltips placed beside message names and profile badges.
use crate::{
    api::{decorations::Sign, theme},
    engine::{
        find::ui::{self as layout, Ui as Symbols},
        patch::fn_at,
    },
    style::{ALIGN_CENTER, Style},
    ui::{
        boxes::{AnyElement, Div, element, push, push_any, styled},
        buttons::icon,
        strings::SharedString,
        symbols::{AnyFn, SYMBOLS, TOOLTIP, zoom},
    },
};
use std::sync::atomic::{AtomicBool, Ordering};

/// How far apart signs are, and from the start, in pixels before the zoom. A profile's row
/// of badges has the same between them, and as much ahead of the first.
const GAP: f32 = 2.0;
const ROW_START: f32 = 2.0;
/// How far a tooltip is from what it is of, as where Discord has something to hover.
const AWAY: f32 = 8.0;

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

unsafe fn signs_by(slot: *mut AnyElement, signs: &[Sign], key: u64, before: bool) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    // SAFETY: as for this function, on the render thread.
    let gap = GAP * unsafe { zoom() };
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
        fn_at::<AnyFn>(symbols.div_into_any)(slot.cast(), &mut row);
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
        fn_at::<AnyFn>(symbols.div_into_any)(slot.cast(), &mut root);
    }
}

/// Places with the labels of `signs`, over the first things in what this goes in. What is
/// drawn stays out of them, so it shows whatever becomes of its label. The first is `start`
/// away from the parent's left.
fn labels(symbols: &Symbols, style: &Style, signs: &[Sign], key: u64, start: f32) -> Div {
    // SAFETY: only called while Discord draws.
    let scale = unsafe { zoom() };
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
        fn_at::<IdFn>(tooltip.with_id)(&mut named, &mut div, &id);
        fn_at::<AttachFn>(tooltip.attach)(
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
