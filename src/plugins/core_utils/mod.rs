//! Opens the pages of Discord's settings that only staff see.
mod find;
mod patch;
mod warning;

use crate::plugins::Plugin;

pub const PLUGIN: Plugin = Plugin {
    name: "CoreUtils",
    description: "Enable Access to Experiments & other dev-only features in Discord!",
    // It opens the page that has ours.
    required: true,
    patches: &[&patch::PATCH],
    ..Plugin::BASE
};
