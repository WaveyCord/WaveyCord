//! Shows the crown of who owns a server, whatever its roles are.
mod settings;

use crate::{
    api::crown,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "ForceOwnerCrown",
    description: "Force the owner crown next to usernames even if the server is large.",
    required: false,
    lines: None,
    needs: &[&crown::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: crown::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: None,
    }),
    page: None,
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    crown::always(|| SETTINGS.get().enabled);
    Ok(())
}
