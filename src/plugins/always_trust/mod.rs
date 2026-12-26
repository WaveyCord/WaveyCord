//! Opens links and downloads without Discord's warnings.
mod page;
mod settings;

use crate::{
    api::links::{self, Warning},
    plugins::{Controls, Plugin},
    ui::kit,
};
use page::draw;
use settings::SETTINGS;

const NAME: &str = "AlwaysTrust";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Removes the annoying untrusted domain and suspicious file popup",
    required: false,
    lines: None,
    needs: &[&links::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: links::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(draw),
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    links::trust(|warning| {
        let settings = SETTINGS.get();
        settings.enabled
            && match warning {
                Warning::Website => settings.domain,
                Warning::Download => settings.file,
            }
    });
    Ok(())
}
