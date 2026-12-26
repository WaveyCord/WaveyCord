//! Discord's own builders, once they are found.
use super::{
    boxes::{AnyElement, Div},
    buttons::Button,
    strings::SharedString,
};
use crate::engine::{
    find::{
        scale::{self, Scale},
        select::{self, Select},
        tooltip::{self, Tooltip},
        ui::Ui as Symbols,
    },
    patch::Patch,
};
use std::{ffi::c_void, sync::OnceLock};

pub(super) type NewFn = unsafe extern "C" fn(*mut Div, *const c_void) -> *mut Div;

pub(super) type ChainFn = unsafe extern "C" fn(*mut Div, *mut Div) -> *mut Div;

pub(super) type ChildFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut Div) -> *mut Div;

pub(super) type TextFn =
    unsafe extern "C" fn(*mut Div, *const SharedString, *const SharedString) -> *mut Div;

/// `into_any(out, &mut component, &Location) -> out`.
pub(super) type ComponentFn =
    unsafe extern "C" fn(*mut AnyElement, *mut Button, *const c_void) -> *mut AnyElement;

pub(super) type AnyFn = unsafe extern "C" fn(*mut c_void, *mut Div) -> *mut c_void;

pub(super) static SYMBOLS: OnceLock<Symbols> = OnceLock::new();

pub(super) static SELECT: OnceLock<Select> = OnceLock::new();

static SCALE: OnceLock<Scale> = OnceLock::new();

pub(super) static TOOLTIP: OnceLock<Tooltip> = OnceLock::new();

pub static TOOLTIPS: Patch<Tooltip> = Patch {
    name: "Names of icons when hovering",
    plugins: &["PlatformIndicators"],
    find: |discord| tooltip::find(discord.index),
    ready: |found| {
        let _ = TOOLTIP.set(found);
        Ok(())
    },
    ..Patch::BASE
};

pub static ZOOM: Patch<Scale> = Patch {
    name: "Icons as large as the zoom",
    plugins: &["PlatformIndicators"],
    find: |discord| scale::find(discord.index),
    ready: |found| {
        let _ = SCALE.set(found);
        Ok(())
    },
    ..Patch::BASE
};

pub static LISTS: Patch<Select> = Patch {
    name: "Drop-down lists",
    plugins: &["every plugin"],
    find: |discord| select::find(discord.index),
    ready: |found| {
        let _ = SELECT.set(found);
        Ok(())
    },
    ..Patch::BASE
};

/// How large Discord draws things at the zoom chosen in its settings, where 1 is as they
/// were designed.
///
/// # Safety
/// On Discord's render thread.
pub(super) unsafe fn scale() -> f32 {
    type ReadFn = unsafe extern "C" fn(usize) -> f32;
    // SAFETY: Discord's own reader, given the key that it gives it itself.
    let read = SCALE
        .get()
        .map(|found| unsafe { std::mem::transmute::<usize, ReadFn>(found.read)(found.key) });
    read.filter(|scale| (0.25..=8.0).contains(scale))
        .unwrap_or(1.0)
}

/// Before the page is drawn.
pub fn initialize(symbols: Symbols) -> Result<(), String> {
    SYMBOLS
        .set(symbols)
        .map_err(|_| "UI already initialized".into())
}

/// Where a style keeps its text's color, and whether it leans.
pub fn text_offsets() -> Option<(usize, usize)> {
    Some(SYMBOLS.get()?.style.as_ref()?.text_offsets())
}

/// Where a style keeps whether, and how, its element is laid out.
pub fn display_offset() -> Option<usize> {
    Some(SYMBOLS.get()?.style.as_ref()?.display)
}

/// The builders of Discord's elements, once they are found.
pub fn elements() -> Option<&'static Symbols> {
    SYMBOLS.get()
}
