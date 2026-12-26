//! Opens the pages of Discord's settings that only staff see.
mod warning;

use crate::{
    api::{self, experiments},
    patches::settings,
    plugins::Plugin,
};

pub const PLUGIN: Plugin = Plugin {
    name: "CoreUtils",
    description: "Enable Access to Experiments & other dev-only features in Discord!",
    // It opens the page that has ours.
    required: true,
    lines: None,
    needs: &[&experiments::PATCH],
    start: Some(start),
    controls: None,
    page: None,
};

fn start() -> Result<(), String> {
    settings::install()?;
    experiments::warn(&warning::WARNING);
    // The pages are of use without it.
    if let Err(error) = api::install() {
        eprintln!("[waveycord] Experiments have no warning: {error}");
    }
    Ok(())
}
