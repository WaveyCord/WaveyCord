//! Boxes, and putting elements in them.
use super::{
    handlers::{PressVtable, listen},
    symbols::{AnyFn, ChainFn, ChildFn, NewFn, SYMBOLS},
};
use crate::{
    engine::find::ui::{self as layout, Ui as Symbols},
    style::{ALIGN_CENTER, JUSTIFY_CENTER, Pen, Style},
};
use std::ffi::c_void;

#[repr(C, align(16))]
pub struct Div(pub(super) [u8; layout::DIV]);

impl Div {
    /// Room for one.
    pub const fn room() -> Self {
        Self([0; layout::DIV])
    }
}

pub(super) fn chain(address: usize, mut div: Div) -> Div {
    let mut out = Div([0; layout::DIV]);
    unsafe { std::mem::transmute::<usize, ChainFn>(address)(&mut out, &mut div) };
    out
}

pub(super) fn push(symbols: &Symbols, mut parent: Div, mut child: Div) -> Div {
    let mut out = Div([0; layout::DIV]);
    unsafe {
        std::mem::transmute::<usize, ChildFn>(symbols.div_child_div)(
            &mut out,
            &mut parent,
            &mut child,
        )
    };
    out
}

pub(super) fn element(symbols: &Symbols) -> Div {
    let mut div = Div([0; layout::DIV]);
    unsafe {
        std::mem::transmute::<usize, NewFn>(symbols.div_new)(
            &mut div,
            symbols.caller as *const c_void,
        )
    };
    chain(symbols.div_flex, div)
}

pub(super) fn column(symbols: &Symbols) -> Div {
    chain(symbols.div_flex_col, element(symbols))
}

pub(super) fn styled(style: &Style, mut div: Div, write: impl FnOnce(&Pen)) -> Div {
    // SAFETY: `div` is a live native Div owned by this frame.
    if let Some(pen) = unsafe { style.pen(div.0.as_mut_ptr()) } {
        write(&pen);
    }
    div
}

/// A column as wide as what it goes in.
pub fn full_column() -> Option<Div> {
    let symbols = SYMBOLS.get()?;
    Some(styled(symbols.style.as_ref()?, column(symbols), |pen| {
        pen.full_width();
    }))
}

/// A row, with a style that `write` gives it.
pub fn row(write: impl FnOnce(&Pen)) -> Option<Div> {
    let symbols = SYMBOLS.get()?;
    Some(styled(symbols.style.as_ref()?, element(symbols), write))
}

/// `div` as an element of any kind.
pub fn any(mut div: Div) -> Option<AnyElement> {
    let symbols = SYMBOLS.get()?;
    let mut out = AnyElement::empty();
    // SAFETY: Discord's own function, with room for one and what it takes over.
    unsafe {
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(
            (&raw mut out).cast(),
            &raw mut div,
        );
    }
    Some(out)
}

/// An empty, unpainted GPUI element that takes no space.
pub fn nothing() -> Option<AnyElement> {
    let symbols = SYMBOLS.get()?;
    let mut div = Div([0; layout::DIV]);
    // SAFETY: Discord's own `div()` builder, given room for one.
    unsafe {
        std::mem::transmute::<usize, NewFn>(symbols.div_new)(
            &mut div,
            symbols.caller as *const c_void,
        );
    }
    any(div)
}

/// Changes the style of a `div` of Discord's.
///
/// # Safety
/// It is a live one, with nobody else changing it.
pub unsafe fn restyle(div: *mut Div, write: impl FnOnce(&Pen)) {
    let style = SYMBOLS.get().and_then(|symbols| symbols.style.as_ref());
    // SAFETY: as for this function.
    if let Some(pen) = style.and_then(|style| unsafe { style.pen(div.cast()) }) {
        write(&pen);
    }
}

/// Where the style of a `div` of Discord's is, for as long as that is not drawn.
///
/// # Safety
/// As for [`restyle`].
pub unsafe fn style_of(div: *mut Div) -> Option<*mut u8> {
    let style = SYMBOLS.get()?.style.as_ref()?;
    // SAFETY: as for this function.
    unsafe { style.pen(div.cast()) }.map(|pen| pen.start())
}

/// Changes the style of a line of a list, which has it right at its start.
///
/// # Safety
/// As for [`restyle`].
pub unsafe fn restyle_line(line: *mut c_void, write: impl FnOnce(&Pen)) {
    let style = SYMBOLS.get().and_then(|symbols| symbols.style.as_ref());
    // SAFETY: as for this function.
    if let Some(pen) = style.and_then(|style| unsafe { style.refine(line.cast()) }) {
        write(&pen);
    }
}

/// Puts `child` in a `parent` of Discord's, and that in `out`, where it has room for it.
///
/// # Safety
/// `parent` is a live one, which is given away.
pub unsafe fn add(out: *mut Div, parent: *mut Div, mut child: Div) -> *mut Div {
    if let Some(symbols) = SYMBOLS.get() {
        // SAFETY: Discord's own builder. A `child` only comes from there being symbols.
        unsafe {
            std::mem::transmute::<usize, ChildFn>(symbols.div_child_div)(out, parent, &mut child)
        };
    }
    out
}

pub fn push_child(parent: &mut Div, child: &mut AnyElement) {
    if let Some(symbols) = SYMBOLS.get() {
        // SAFETY: moves a live element into a live `Div`.
        unsafe { push_any(symbols, parent, child) };
    }
}

/// Puts `div` where Discord has room for one of its own, which is smaller than ours.
///
/// # Safety
/// `out` is that room, with nothing in it yet.
pub unsafe fn place(out: *mut Div, mut div: Div) -> bool {
    let Some(mut around) = full_column() else {
        return false;
    };
    let Some(symbols) = SYMBOLS.get() else {
        return false;
    };
    // SAFETY: Discord's own builder, which writes as much as one of its own takes.
    unsafe {
        std::mem::transmute::<usize, ChildFn>(symbols.div_child_div)(out, &mut around, &mut div)
    };
    true
}

/// `dialog` centered over the settings, it and its surroundings listening for
/// presses.
pub fn backdrop(
    dialog: &mut AnyElement,
    card: &'static PressVtable,
    scrim: &'static PressVtable,
) -> Option<Div> {
    let symbols = SYMBOLS.get()?;
    let style = symbols.style.as_ref()?;
    let mut front = listen(symbols, element(symbols), 1, card);
    push_child(&mut front, dialog);
    let back = styled(style, element(symbols), |pen| {
        pen.cover();
        pen.align_items(ALIGN_CENTER);
        pen.justify_content(JUSTIFY_CENTER);
    });
    let back = match &symbols.paint {
        Some(paint) => painted(paint.background, back, paint.scrim),
        None => back,
    };
    let back = listen(symbols, back, 1, scrim);
    Some(push(symbols, back, front))
}

/// Lays `over` on the element in `slot`.
///
/// # Safety
/// `slot` holds a live rendered element, on the render thread.
pub unsafe fn cover(slot: *mut AnyElement, over: Div) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    let mut root = styled(style, element(symbols), |pen| pen.cover());
    unsafe {
        let mut below = slot.read();
        push_any(symbols, &mut root, &raw mut below);
        root = push(symbols, root, over);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut root);
    }
}

pub(super) unsafe fn push_any(symbols: &Symbols, parent: &mut Div, child: *mut AnyElement) {
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut AnyElement)>(
            symbols.push,
        )(parent.0.as_mut_ptr().add(symbols.children).cast(), child);
    }
}

/// `div` painted with one of Discord's colors.
pub(super) fn painted(painter: usize, mut div: Div, color: u32) -> Div {
    let mut out = Div([0; layout::DIV]);
    // SAFETY: Discord's own builder, which moves the box into a buffer that is
    // larger than it.
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut Div, *mut Div, u32) -> *mut Div>(
            painter,
        )(&mut out, &mut div, color);
    }
    out
}

/// A column that looks like Discord's own cards.
pub(super) fn card(symbols: &Symbols, style: &Style) -> Div {
    let card = styled(style, column(symbols), |pen| {
        pen.gap(0.5);
        pen.padding(0.75);
        pen.rounded(0.5);
        if symbols.paint.is_some() {
            pen.outline(true);
        }
    });
    let Some(paint) = &symbols.paint else {
        return card;
    };
    let card = painted(paint.background, card, paint.surface);
    painted(paint.border, card, paint.outline)
}

#[repr(C, align(8))]
pub struct AnyElement(pub [u8; layout::ANY_ELEMENT]);

impl AnyElement {
    pub const fn empty() -> Self {
        Self([0; layout::ANY_ELEMENT])
    }

    /// Whether there is none. It starts with a pointer.
    pub fn is_empty(&self) -> bool {
        self.0[..8] == [0; 8]
    }
}
