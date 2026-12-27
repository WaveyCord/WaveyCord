//! Keeps the dots of someone typing still.
mod find;
mod patch;
mod settings;

use crate::{
    api,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoTypingAnimation",
    description: "Disables the CPU-intensive typing dots animation",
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
