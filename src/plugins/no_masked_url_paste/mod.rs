//! Pastes a link over selected text as it is.
mod settings;

use crate::{
    api::paste,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoMaskedUrlPaste",
    description: "Pasting a link while having text selected will not paste as masked URL",
    required: false,
    lines: None,
    needs: &[&paste::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: paste::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: None,
    }),
    page: None,
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    paste::plainly(|| SETTINGS.get().enabled);
    Ok(())
}
