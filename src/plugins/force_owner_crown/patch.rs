//! Tells which servers show a crown next to who owns them.
use super::{find::find, settings::SETTINGS};
use crate::engine::patch::{Patch, function};
use std::sync::OnceLock;

/// Whether to show who owns a server, and their id either way.
#[repr(C)]
struct Crowned {
    shown: u64,
    owner: u64,
}

/// `crowned(server) -> (bool, owner)`.
type CrownedFn = unsafe extern "C" fn(usize) -> Crowned;

static CROWNED: OnceLock<CrownedFn> = OnceLock::new();

pub fn ready() -> bool {
    CROWNED.get().is_some()
}

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Crowns of owners",
    find: |discord| find(discord.index),
    replacement: &[function(|&found| found, &CROWNED, crowned_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn crowned_detour(server: usize) -> Crowned {
    let mut crowned = unsafe { CROWNED.wait()(server) };
    if enabled() {
        crowned.shown = 1;
    }
    crowned
}

fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}
