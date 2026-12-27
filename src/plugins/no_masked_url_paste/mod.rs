//! Pastes a link over selected text as it is.
mod find;
mod patch;
mod settings;

use crate::{
    api,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoMaskedUrlPaste",
    description: "Pasting a link while having text selected will not paste as masked URL",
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
