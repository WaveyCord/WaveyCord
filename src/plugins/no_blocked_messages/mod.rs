//! Hides blocked and ignored messages from chat, and optionally ignores incoming ones.
mod find;
mod page;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::flux,
    plugins::{CREDIT_NEON, Controls, Plugin},
};
use page::draw;
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "NoBlockedMessages",
    description: "Hides all blocked/ignored messages from chat completely",
    credit: CREDIT_NEON,
    patches: &[&patch::TOGGLE, &patch::HELD, &patch::INCOMING],
    needs: &[&flux::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(draw),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    flux::intercept(patch::observe);
    Ok(())
}
