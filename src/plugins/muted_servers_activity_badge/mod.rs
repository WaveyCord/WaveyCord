//! Keeps the badge of who is in voice on muted servers.
mod settings;

use crate::{
    api::activity,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "MutedServersActivityBadge",
    description: "Keeps the servers activity badge visible even when server is muted.",
    required: false,
    lines: None,
    needs: &[&activity::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: activity::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: None,
    }),
    page: None,
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    activity::keep_muted(|| SETTINGS.get().enabled);
    Ok(())
}
