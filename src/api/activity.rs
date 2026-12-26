//! Tells which servers have a badge of who is in their voice channels.
use crate::engine::{
    find::activity,
    patch::{Patch, call},
};
use std::sync::OnceLock;

/// `muted(state, server) -> bool`.
type MutedFn = unsafe extern "C" fn(usize, u64) -> bool;

static MUTED: OnceLock<MutedFn> = OnceLock::new();
static ASKED: OnceLock<fn() -> bool> = OnceLock::new();

/// Has muted servers keep the badge while `asked` says so.
pub fn keep_muted(asked: fn() -> bool) {
    let _ = ASKED.set(asked);
}

pub fn ready() -> bool {
    MUTED.get().is_some()
}

pub(super) static PATCH: Patch<usize> = Patch {
    name: "Badges of muted servers",
    plugins: &["MutedServersActivityBadge"],
    find: |discord| activity::find(discord.index),
    replacement: &[call(|&found| found, &MUTED, muted_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn muted_detour(state: usize, server: u64) -> bool {
    let asked = || ASKED.get().is_some_and(|asked| asked());
    if std::panic::catch_unwind(asked).unwrap_or(false) {
        return false;
    }
    unsafe { MUTED.wait()(state, server) }
}
