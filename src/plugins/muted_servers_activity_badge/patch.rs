//! Tells which servers have a badge of who is in their voice channels.
use super::{find::find, settings::SETTINGS};
use crate::engine::patch::{Patch, call};
use std::sync::OnceLock;

/// `muted(state, server) -> bool`.
type MutedFn = unsafe extern "C" fn(usize, u64) -> bool;

static MUTED: OnceLock<MutedFn> = OnceLock::new();

pub fn ready() -> bool {
    MUTED.get().is_some()
}

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Badges of muted servers",
    find: |discord| find(discord.index),
    replacement: &[call(|&found| found, &MUTED, muted_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn muted_detour(state: usize, server: u64) -> bool {
    if enabled() {
        return false;
    }
    unsafe { MUTED.wait()(state, server) }
}

fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}
