//! Keeps the badge of who is in voice on muted servers.
mod find;
mod patch;
mod settings;

use crate::{
    api,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "MutedServersActivityBadge",
    description: "Keeps the servers activity badge visible even when server is muted.",
    required: false,
    lines: None,
    patches: &[&patch::PATCH],
    needs: &[],
    start: Some(api::install),
    controls: Some(&Controls {
        ready: patch::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: None,
    }),
    page: None,
};
