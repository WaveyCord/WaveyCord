//! A button below the one for direct messages that marks every server as read.
mod patch;
mod servers;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{App, flux, rail, user},
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

const NAME: &str = "ReadAllNotificationsButton";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Read all server notifications with a single button click!",
    required: false,
    lines: None,
    patches: &[&patch::PATCH],
    needs: &[&flux::PATCH, &rail::PATCH, &user::CLIENTS],
    start: Some(start),
    controls: Some(&Controls {
        ready: || rail::ready() && patch::ready(),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: None,
    }),
    page: None,
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    flux::intercept(|event| {
        if matches!(event.name, "GUILD_CREATE" | "GUILD_DELETE") {
            servers::changed();
        }
        flux::Action::Pass
    });
    rail::add(rail::Button {
        id: "waveycord-read-all",
        label: "Read All",
        color: "interactive-icon-default",
        shown: || {
            let shown = SETTINGS.get().enabled && patch::ready();
            if shown {
                servers::load();
            }
            shown
        },
        click: read_all,
    });
    Ok(())
}

fn read_all(app: &App) {
    let servers = servers::known();
    if servers.is_empty() {
        eprintln!("[waveycord] {NAME}: the servers are not known yet, try again.");
        return;
    }
    if let Err(error) = patch::mark(&servers, app) {
        eprintln!("[waveycord] {NAME}: {error}");
    }
}
