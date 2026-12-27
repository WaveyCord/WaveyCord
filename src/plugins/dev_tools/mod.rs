//! Opens Discord's own developer tools, which only its staff get to see otherwise.
mod address;
mod find;
mod patch;
mod settings;
mod tabs;

use crate::{
    api,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "DevTools",
    description: "Opens Discord's developer tools",
    required: false,
    lines: None,
    patches: &[
        &patch::PATCH,
        &patch::RECORDER,
        &patch::PAGE,
        &address::PATCH,
        &tabs::PATCH,
    ],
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
