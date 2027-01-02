//! Pastes a link over selected text as it is.
mod find;
mod patch;
mod settings;

use crate::plugins::{Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoMaskedUrlPaste",
    description: "Pasting a link while having text selected will not paste as masked URL",
    patches: &[&patch::PATCH],
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};
