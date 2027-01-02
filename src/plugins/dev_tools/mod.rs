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
    api::http,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "DevTools",
    description: "Opens Discord's developer tools",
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
    start: Some(start),
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(page::draw),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    http::intercept(overrides::answer);
    Ok(())
}
