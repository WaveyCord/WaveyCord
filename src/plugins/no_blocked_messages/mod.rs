//! Hides blocked and ignored messages from chat, and optionally ignores incoming ones.
mod find;
mod page;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{self, flux},
    plugins::{Controls, Plugin},
    ui::kit,
};
use page::draw;
use settings::SETTINGS;

const NAME: &str = "NoBlockedMessages";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Hides all blocked/ignored messages from chat completely",
    required: false,
    lines: None,
    patches: &[&patch::TOGGLE, &patch::HELD, &patch::INCOMING],
    needs: &[&flux::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: patch::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(draw),
};

fn start() -> Result<(), String> {
    api::install()?;
    flux::intercept(patch::observe);
    Ok(())
}
