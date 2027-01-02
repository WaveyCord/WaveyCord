//! Raises the maximum zoom limit in Discord's avatar crop tool.
mod find;
mod page;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::plugins::{CREDIT_HELIUM, Controls, Plugin};
use page::draw;
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "UnlockedAvatarZoom",
    description: "Allows you to zoom in further in the image crop tool when changing your avatar",
    credit: CREDIT_HELIUM,
    patches: &[&patch::PATCH],
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(draw),
    ..Plugin::BASE
};
