//! Shows the crown of who owns a server, whatever its roles are.
mod find;
mod patch;
mod settings;

use crate::plugins::{Controls, Plugin};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "ForceOwnerCrown",
    description: "Force the owner crown next to usernames even if the server is large.",
    patches: &[&patch::PATCH],
    controls: Some(&Controls {
        ready: Some(patch::ready),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};
