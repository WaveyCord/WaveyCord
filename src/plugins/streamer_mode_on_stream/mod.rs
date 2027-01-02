//! Automatically enables streamer mode when you start streaming in Discord.
mod find;
mod patch;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{flux, user},
    plugins::{CREDIT_HELIUM, Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "StreamerModeOnStream",
    description: "Automatically enables streamer mode when you start streaming in Discord",
    credit: CREDIT_HELIUM,
    patches: &[&patch::PATCH],
    needs: &[&flux::PATCH, &user::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    flux::intercept(patch::observe);
    Ok(())
}
