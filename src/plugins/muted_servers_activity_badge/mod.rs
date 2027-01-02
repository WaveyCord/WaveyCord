//! Keeps the badge of who is in voice on muted servers.
mod find;
mod patch;
mod settings;

use crate::plugins::{Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "MutedServersActivityBadge",
    description: "Keeps the servers activity badge visible even when server is muted.",
    patches: &[&patch::PATCH],
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};
