//! Keeps the dots of someone typing still.
mod settings;

use crate::{
    api::typing,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoTypingAnimation",
    description: "Disables the CPU-intensive typing dots animation",
    required: false,
    lines: None,
    needs: &[&typing::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: typing::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: None,
    }),
    page: None,
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    typing::still(|| SETTINGS.get().enabled);
    Ok(())
}
