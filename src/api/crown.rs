//! Tells which servers show a crown next to who owns them.
use crate::engine::{
    find::crown,
    patch::{Patch, function},
};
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
static ASKED: OnceLock<fn() -> bool> = OnceLock::new();

/// Has every server show the crown while `asked` says so.
pub fn always(asked: fn() -> bool) {
    let _ = ASKED.set(asked);
}

pub fn ready() -> bool {
    CROWNED.get().is_some()
}

pub(super) static PATCH: Patch<usize> = Patch {
    name: "Crowns of owners",
    plugins: &["ForceOwnerCrown"],
    find: |discord| crown::find(discord.index),
    replacement: &[function(|&found| found, &CROWNED, crowned_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn crowned_detour(server: usize) -> Crowned {
    let mut crowned = unsafe { CROWNED.wait()(server) };
    let asked = || ASKED.get().is_some_and(|asked| asked());
    if std::panic::catch_unwind(asked).unwrap_or(false) {
        crowned.shown = 1;
    }
    crowned
}
