//! Tells what a link that is pasted over selected text becomes.
use crate::engine::{
    find::paste::{self, NONE},
    patch::{Patch, function},
};
use std::sync::OnceLock;

/// `mask(out, selected, length, pasted, length) -> out`.
type MaskFn = unsafe extern "C" fn(*mut u64, *const u8, usize, *const u8, usize) -> *mut u64;

static MASK: OnceLock<MaskFn> = OnceLock::new();
static ASKED: OnceLock<fn() -> bool> = OnceLock::new();

/// Has the link replace the text, as any other text would, while `asked` says so.
pub fn plainly(asked: fn() -> bool) {
    let _ = ASKED.set(asked);
}

pub fn ready() -> bool {
    MASK.get().is_some()
}

pub(super) static PATCH: Patch<usize> = Patch {
    name: "Links pasted over text",
    plugins: &["NoMaskedUrlPaste"],
    find: |discord| paste::find(discord.index),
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
    let asked = || ASKED.get().is_some_and(|asked| asked());
    if std::panic::catch_unwind(asked).unwrap_or(false) {
        // SAFETY: there is room for a text, and this stands for none.
        unsafe { out.write(NONE) };
        return out;
    }
    unsafe { MASK.wait()(out, selected, selected_length, pasted, pasted_length) }
}
