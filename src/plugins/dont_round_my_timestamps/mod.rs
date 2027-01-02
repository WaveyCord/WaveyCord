//! Always rounds relative timestamps down instead of up.
mod find;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::plugins::{CREDIT_HELIUM, Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "DontRoundMyTimestamps",
    description: "Always rounds relative timestamps down, so 7.6y becomes 7y instead of 8y",
    credit: CREDIT_HELIUM,
    patches: &[&patch::PATCH],
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};
