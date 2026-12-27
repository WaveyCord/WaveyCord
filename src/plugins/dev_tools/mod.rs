//! Opens Discord's own developer tools, which only its staff get to see otherwise.
mod address;
mod copy;
mod details;
mod elements;
mod find;
mod originals;
mod overrides;
mod page;
mod parts;
mod patch;
mod requests;
mod settings;
mod tabs;
mod window;

use crate::{
    api::{self, http},
    plugins::{Controls, Plugin},
    ui::kit,
};
use settings::SETTINGS;

const NAME: &str = "DevTools";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Opens Discord's developer tools",
    required: false,
    lines: None,
    patches: &[
        &patch::PATCH,
        &patch::RECORDER,
        &patch::PAGE,
        &address::PATCH,
        &requests::PATCH,
        &requests::TABLE,
        &requests::NOISE,
        &requests::TOOLS,
        &originals::PATCH,
        &details::PATCH,
        &copy::PATCH,
        &elements::PATCH,
        &elements::MARKS,
        &elements::PICKS,
        &elements::PANES,
        &tabs::PATCH,
        &window::PATCH,
    ],
    needs: &[],
    start: Some(start),
    controls: Some(&Controls {
        ready: patch::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(page::draw),
};

fn start() -> Result<(), String> {
    api::install()?;
    http::intercept(overrides::answer);
    Ok(())
}
