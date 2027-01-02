//! Shortens the `TOGGLE_HELP` combo slices at startup so F1 is dropped.
use super::{
    find::{Keybinds, find},
    settings::SETTINGS,
};
use crate::engine::patch::{Patch, byte};

/// Always reports ready so the switch stays visible when the startup predicate skipped patching.
pub fn ready() -> bool {
    true
}

pub(crate) static PATCH: Patch<Keybinds> = Patch {
    name: "F1 help keybind",
    predicate: || SETTINGS.get().enabled,
    find: |discord| find(discord.index),
    replacement: &[
        byte(|found| found.runtime, |_| [2, 1]),
        byte(|found| found.display, |_| [2, 1]),
    ],
    ..Patch::BASE
};
