//! Opens links and downloads without Discord's warnings.
mod find;
mod page;
mod patch;
mod settings;

use crate::plugins::{Controls, Plugin};
use page::draw;
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "AlwaysTrust",
    description: "Removes the annoying untrusted domain and suspicious file popup",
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
