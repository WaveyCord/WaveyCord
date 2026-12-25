//! Decides which links Discord warns about before it opens them. Those it knows to be
//! dangerous it always warns about.
use super::http::memory::{Buffer, HEAP};
use crate::engine::{
    find::links::{Links, NOTHING},
    hook,
};
use std::{
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

/// What Discord is about to warn about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    /// A website the user has not said they trust.
    Website,
    /// A file that may be harmful.
    Download,
}

/// Whether to go without a warning.
pub type Trust = fn(Warning) -> bool;

type JudgeFn = unsafe extern "C" fn(*mut u8, *const c_void, *const u8, usize, u32) -> *mut u8;
type DownloadFn = unsafe extern "C" fn(*mut u64, *const u8, usize) -> *mut u64;

static FOUND: OnceLock<Links> = OnceLock::new();
static JUDGE: OnceLock<JudgeFn> = OnceLock::new();
static DOWNLOAD: OnceLock<DownloadFn> = OnceLock::new();
static TRUSTS: RwLock<Vec<Trust>> = RwLock::new(Vec::new());

/// Leaves out the warnings that `trust` says to.
pub fn trust(trust: Trust) {
    TRUSTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(trust);
}

/// Whether both hooks are in.
pub fn ready() -> bool {
    DOWNLOAD.get().is_some()
}

fn trusted(warning: Warning) -> bool {
    let trusts = TRUSTS.read().unwrap_or_else(PoisonError::into_inner);
    trusts.iter().any(|trust| trust(warning))
}

pub(super) fn install(found: Links) -> Result<(), String> {
    let _ = FOUND.set(found);
    // SAFETY: Discord's threads have not started, and the detours have the signatures
    // of what they take the place of.
    unsafe {
        let judge = hook::entry(found.judge, judge_detour as *const () as usize)?;
        let _ = JUDGE.set(std::mem::transmute::<usize, JudgeFn>(judge));
        let download = hook::entry(found.download, download_detour as *const () as usize)?;
        let _ = DOWNLOAD.set(std::mem::transmute::<usize, DownloadFn>(download));
    }
    Ok(())
}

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
            && std::panic::catch_unwind(|| trusted(Warning::Website)).unwrap_or(false)
        {
            let shown = out.add(found.shown).cast::<Buffer>().read_unaligned();
            shown.release(heap);
            kind.write(found.open);
        }
        verdict
    }
}

unsafe extern "C" fn download_detour(out: *mut u64, url: *const u8, length: usize) -> *mut u64 {
    if std::panic::catch_unwind(|| trusted(Warning::Download)).unwrap_or(false) {
        unsafe { out.write(NOTHING) };
        return out;
    }
    unsafe { DOWNLOAD.wait()(out, url, length) }
}
