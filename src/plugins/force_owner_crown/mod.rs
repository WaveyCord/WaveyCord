//! Shows the crown of who owns a server, whatever its roles are.
mod find;
mod patch;
mod settings;

use crate::{
    api,
    plugins::{Controls, Plugin},
};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "ForceOwnerCrown",
    description: "Force the owner crown next to usernames even if the server is large.",
    required: false,
    lines: None,
    patches: &[&patch::PATCH],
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
