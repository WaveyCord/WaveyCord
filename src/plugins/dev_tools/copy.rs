//! Puts text on the clipboard, by the function that Discord's own tools do it with.
use super::find;
use crate::{
    api::{
        App,
        http::memory::{Buffer, HEAP},
    },
    engine::patch::{Patch, keep},
};
use std::{ffi::c_void, sync::OnceLock};

type CopyFn = unsafe extern "C" fn(*mut Buffer, *mut c_void);

static COPY: OnceLock<CopyFn> = OnceLock::new();

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Copying text",
    find: |discord| find::copy(discord.index),
    replacement: &[keep(|&found| found, &COPY)],
    ..Patch::BASE
};

pub(super) fn copy(text: &str, app: &App) {
    if let (Some(copy), Some(heap)) = (COPY.get(), HEAP.get()) {
        let mut text = heap.text(text.as_bytes());
        // SAFETY: a `String` from Discord's allocator, which is given away, and the live app.
        unsafe { copy(&raw mut text, app.as_ptr()) };
    }
}
