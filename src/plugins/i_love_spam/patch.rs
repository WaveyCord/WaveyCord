//! Reclassifies hidden spammer message groups as ungrouped so Discord renders them normally.
use super::{find::find, settings::SETTINGS};
use crate::engine::patch::{Patch, function};
use std::{ffi::c_void, sync::OnceLock};

/// Collapsed group kind for messages from likely spammers.
pub(super) const KIND_SPAMMER: u8 = 3;
/// Collapsed group kind sentinel indicating no collapsed group.
pub(super) const KIND_NONE: u8 = 0xFF;

/// Collapsed group description returned by Discord's message grouping helper.
#[repr(C)]
struct Group {
    first_index: usize,
    group_id: u64,
    count: usize,
    kind: u8,
}

type GroupFn =
    unsafe extern "C" fn(*mut Group, *const c_void, usize, usize, *const u64, usize) -> *mut Group;

static HELD_GROUP: OnceLock<GroupFn> = OnceLock::new();

pub fn ready() -> bool {
    HELD_GROUP.get().is_some()
}

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Likely spammer messages",
    find: |discord| find(discord.index),
    replacement: &[function(|&func| func, &HELD_GROUP, held_group_detour)],
    ..Patch::BASE
};

pub(super) fn should_unhide(enabled: bool, kind: u8) -> bool {
    enabled && kind == KIND_SPAMMER
}

unsafe extern "C" fn held_group_detour(
    out: *mut Group,
    rows: *const c_void,
    len: usize,
    index: usize,
    boundaries: *const u64,
    boundaries_len: usize,
) -> *mut Group {
    let result = unsafe { HELD_GROUP.wait()(out, rows, len, index, boundaries, boundaries_len) };
    if !out.is_null() {
        let group = unsafe { &mut *out };
        if group.kind == KIND_SPAMMER {
            let enabled = std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false);
            if should_unhide(enabled, group.kind) {
                group.kind = KIND_NONE;
            }
        }
    }
    result
}
