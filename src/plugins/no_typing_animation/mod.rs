//! Keeps the dots of someone typing still.
mod find;
mod patch;
mod settings;

use crate::plugins::{Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoTypingAnimation",
    description: "Disables the CPU-intensive typing dots animation",
    patches: &[&patch::PATCH],
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};
