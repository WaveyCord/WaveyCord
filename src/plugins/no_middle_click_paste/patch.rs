//! Returns an empty primary selection when middle-click paste is disabled.
use super::{find::find, settings::SETTINGS};
use crate::engine::patch::{Patch, function};
use std::{ffi::c_void, sync::OnceLock};

/// Niche sentinel representing `None` in the returned option value.
pub(super) const NONE: u64 = u64::MAX;

/// `read_from_primary(out, platform) -> out`.
type ReadFromPrimary = unsafe extern "C" fn(*mut u64, *const c_void) -> *mut u64;

static ORIG: OnceLock<ReadFromPrimary> = OnceLock::new();

pub fn ready() -> bool {
    ORIG.get().is_some()
}

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Linux primary selection paste",
    find: |discord| find(discord.index),
    replacement: &[function(|&found| found, &ORIG, read_from_primary_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn read_from_primary_detour(out: *mut u64, platform: *const c_void) -> *mut u64 {
    if suppress(out, enabled()) {
        return out;
    }
    unsafe { ORIG.wait()(out, platform) }
}

/// Writes `NONE` into `out` and reports whether the original read should be skipped.
pub(super) fn suppress(out: *mut u64, active: bool) -> bool {
    if !active || out.is_null() {
        return false;
    }
    // SAFETY: caller provides writable storage for the returned option value.
    unsafe { out.write(NONE) };
    true
}

fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}
