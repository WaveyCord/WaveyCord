//! Disables pasting from the X11 primary selection on middle-click.
mod find;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::plugins::{CREDIT_HELIUM, Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoMiddleClickPaste",
    description: "Disable Linux middle-click paste - Linux only",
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
