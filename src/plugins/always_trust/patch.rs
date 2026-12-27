//! Decides which links Discord warns about before it opens them. Those it knows to be
//! dangerous it always warns about.
use super::{
    find::{Links, NOTHING, find},
    settings::{SETTINGS, Settings},
};
use crate::{
    api::http::memory::{Buffer, HEAP},
    engine::patch::{Patch, function},
};
use std::{ffi::c_void, sync::OnceLock};

type JudgeFn = unsafe extern "C" fn(*mut u8, *const c_void, *const u8, usize, u32) -> *mut u8;
type DownloadFn = unsafe extern "C" fn(*mut u64, *const u8, usize) -> *mut u64;

static FOUND: OnceLock<Links> = OnceLock::new();
static JUDGE: OnceLock<JudgeFn> = OnceLock::new();
static DOWNLOAD: OnceLock<DownloadFn> = OnceLock::new();

/// Whether both hooks are in.
pub fn ready() -> bool {
    DOWNLOAD.get().is_some()
}

/// Whether to go without the warning that `chosen` is about.
fn trusted(chosen: fn(&Settings) -> bool) -> bool {
    std::panic::catch_unwind(|| {
        let settings = SETTINGS.get();
        settings.enabled && chosen(&settings)
    })
    .unwrap_or(false)
}

pub(crate) static PATCH: Patch<Links> = Patch {
    name: "Link warnings",
    find: |discord| find(discord.index),
    replacement: &[
        function(|found| found.judge, &JUDGE, judge_detour),
        function(|found| found.download, &DOWNLOAD, download_detour),
    ],
    ready: |found| {
        let _ = FOUND.set(found);
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn judge_detour(
    out: *mut u8,
    state: *const c_void,
    url: *const u8,
    length: usize,
    flag: u32,
) -> *mut u8 {
    unsafe {
        let verdict = JUDGE.wait()(out, state, url, length, flag);
        let found = FOUND.wait();
        let kind = out.cast::<u64>();
        // SAFETY: a whole verdict. One to open has the same link and nothing after it,
        // so the name that an untrusted one also has is freed.
        if kind.read() == found.untrusted
            && out.add(found.app).read() == 0
            && let Some(heap) = HEAP.get()
            && trusted(|settings| settings.domain)
        {
            let shown = out.add(found.shown).cast::<Buffer>().read_unaligned();
            shown.release(heap);
            kind.write(found.open);
        }
        verdict
    }
}

unsafe extern "C" fn download_detour(out: *mut u64, url: *const u8, length: usize) -> *mut u64 {
    if trusted(|settings| settings.file) {
        unsafe { out.write(NOTHING) };
        return out;
    }
    unsafe { DOWNLOAD.wait()(out, url, length) }
}
