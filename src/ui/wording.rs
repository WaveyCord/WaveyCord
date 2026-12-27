//! Text in Discord's styles.
use super::{
    boxes::{Div, column, element, push, styled},
    buttons::Button,
    strings::SharedString,
    symbols::SYMBOLS,
};
use crate::engine::find::ui::{self as layout, Ui as Symbols};
use std::ffi::c_void;

/// A title right over what it is about.
pub(super) fn text(symbols: &Symbols, title: &'static str, description: &'static str) -> Div {
    let mut block = column(symbols);
    if let Some(style) = &symbols.style {
        block = styled(style, block, |pen| pen.gap(0.25));
    }
    block = push(symbols, block, words(symbols, true, title));
    push(symbols, block, words(symbols, false, description))
}

/// A short line of Discord's muted text, as wide as it is.
pub(super) fn muted(symbols: &Symbols, line: &'static str) -> Div {
    let mut parent = element(symbols);
    let mut out = Div([0; layout::DIV]);
    let mut native = Button([0; layout::SCRATCH]);
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
        >(symbols.text_muted)(&mut native, &SharedString::new(line));
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(symbols.child_text)(&mut out, &mut parent, &mut native);
    }
    out
}

/// A line of Discord's own text, wrapping where it has to: a heading, or muted.
pub(super) fn words(symbols: &Symbols, heading: bool, line: &'static str) -> Div {
    set(
        symbols,
        heading.then_some(symbols.title),
        SharedString::new(line),
    )
}

/// Text in the size and the color of most of Discord's.
pub(super) fn body(symbols: &Symbols, line: &'static str) -> Div {
    const BODY: u32 = 0xF;
    set(symbols, Some(BODY), SharedString::new(line))
}

/// Text in one of Discord's styles, by its number, in the color of most text.
pub fn written(style: u32, line: &str) -> Option<Div> {
    Some(set(SYMBOLS.get()?, Some(style), SharedString::fresh(line)))
}

/// Text in one of Discord's styles, by its number, or muted.
fn set(symbols: &Symbols, typography: Option<u32>, line: SharedString) -> Div {
    // Text wraps in a column as wide as its parent, which a row does not limit.
    let mut parent = column(symbols);
    if let Some(style) = &symbols.style {
        parent = styled(style, parent, |pen| pen.shrinkable());
    }
    let mut out = Div([0; layout::DIV]);
    let mut native = Button([0; layout::SCRATCH]);
    // It is given away, and let go of by who has it last.
    let line = std::mem::ManuallyDrop::new(line);
    let line: &SharedString = &line;
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        if let Some(typography) = typography {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(
                    *mut Button,
                    u32,
                    *const SharedString,
                    *const c_void,
                ) -> *mut Button,
            >(symbols.text_styled)(
                &mut native,
                typography,
                line,
                symbols.caller as *const c_void,
            );
        } else {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
            >(symbols.text_muted)(&mut native, line);
        }
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(symbols.child_text)(&mut out, &mut parent, &mut native);
    }
    out
}
