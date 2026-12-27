//! Opens the pages of Discord's settings that only staff see.
mod find;
mod patch;
mod warning;

use crate::{api, patches::settings, plugins::Plugin};

pub const PLUGIN: Plugin = Plugin {
    name: "CoreUtils",
    description: "Enable Access to Experiments & other dev-only features in Discord!",
    // It opens the page that has ours.
    required: true,
    lines: None,
    patches: &[&patch::PATCH],
    needs: &[],
    start: Some(start),
    controls: None,
    page: None,
};

fn start() -> Result<(), String> {
    settings::install()?;
    // The pages are of use without it.
    if let Err(error) = api::install() {
        eprintln!("[waveycord] Experiments have no warning: {error}");
    }
    Ok(())
}
