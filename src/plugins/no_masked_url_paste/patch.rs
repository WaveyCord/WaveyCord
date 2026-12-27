//! Tells what a link that is pasted over selected text becomes.
use super::{
    find::{NONE, find},
    settings::SETTINGS,
};
use crate::engine::patch::{Patch, function};
use std::sync::OnceLock;

/// `mask(out, selected, length, pasted, length) -> out`.
type MaskFn = unsafe extern "C" fn(*mut u64, *const u8, usize, *const u8, usize) -> *mut u64;

static MASK: OnceLock<MaskFn> = OnceLock::new();

pub fn ready() -> bool {
    MASK.get().is_some()
}

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Links pasted over text",
    find: |discord| find(discord.index),
    replacement: &[function(|&found| found, &MASK, mask_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn mask_detour(
    out: *mut u64,
    selected: *const u8,
    selected_length: usize,
    pasted: *const u8,
    pasted_length: usize,
) -> *mut u64 {
    if enabled() {
        // SAFETY: there is room for a text, and this stands for none.
        unsafe { out.write(NONE) };
        return out;
    }
    unsafe { MASK.wait()(out, selected, selected_length, pasted, pasted_length) }
}

fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}
