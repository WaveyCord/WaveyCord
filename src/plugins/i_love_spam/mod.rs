//! Keeps messages from likely spammers visible in chat instead of collapsing them.
mod find;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::plugins::{CREDIT_HELIUM, Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "iLoveSpam",
    description: "Do not hide messages from 'likely spammers'",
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
