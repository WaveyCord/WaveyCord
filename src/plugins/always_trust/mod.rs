//! Opens links and downloads without Discord's warnings.
mod find;
mod page;
mod patch;
mod settings;

use crate::{
    api,
    plugins::{Controls, Plugin},
    ui::kit,
};
use page::draw;
use settings::SETTINGS;

const NAME: &str = "AlwaysTrust";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Removes the annoying untrusted domain and suspicious file popup",
    required: false,
    lines: None,
    patches: &[&patch::PATCH],
    needs: &[],
    start: Some(api::install),
    controls: Some(&Controls {
        ready: patch::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(draw),
};
