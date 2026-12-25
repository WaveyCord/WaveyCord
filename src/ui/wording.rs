//! Text in Discord's styles.
use super::{
    boxes::{Div, column, element, styled},
    buttons::Button,
    strings::SharedString,
    symbols::TextFn,
};
use crate::engine::find::ui::{self as layout, Ui as Symbols};
use std::ffi::c_void;

pub(super) fn text(symbols: &Symbols, title: &'static str, description: &'static str) -> Div {
    let mut out = Div([0; layout::DIV]);
    unsafe {
        std::mem::transmute::<usize, TextFn>(symbols.text_block)(
            &mut out,
            &SharedString::new(title),
            &SharedString::new(description),
        );
    }
    out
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
    // Text wraps in a column as wide as its parent, which a row does not limit.
    let mut parent = column(symbols);
    if let Some(style) = &symbols.style {
        parent = styled(style, parent, |pen| pen.shrinkable());
    }
    let mut out = Div([0; layout::DIV]);
    let mut native = Button([0; layout::SCRATCH]);
    let line = SharedString::new(line);
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        if heading {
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
                symbols.title,
                &line,
                symbols.caller as *const c_void,
            );
        } else {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
            >(symbols.text_muted)(&mut native, &line);
        }
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(symbols.child_text)(&mut out, &mut parent, &mut native);
    }
    out
}
