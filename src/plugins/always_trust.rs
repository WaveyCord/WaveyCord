//! A native take on Vencord's AlwaysTrust (GPL-3.0-or-later).
use super::{Controls, Plugin};
use crate::{
    api::links::{self, Warning},
    storage::Kept,
    ui::kit::{self, Page},
};
use serde::{Deserialize, Serialize};

const NAME: &str = "AlwaysTrust";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Removes the annoying untrusted domain and suspicious file popup",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: links::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

static SETTINGS: Kept<Settings> = Kept::new("always-trust");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    domain: bool,
    file: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            domain: true,
            file: true,
        }
    }
}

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

fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "domain",
        "Domain",
        "Remove the untrusted domain popup when opening links. Sites Discord knows to be \
         dangerous, and links that open other apps, still ask.",
        now.domain,
        |_| SETTINGS.change(|settings| settings.domain = !settings.domain),
    );
    page.toggle(
        "file",
        "File",
        "Remove the 'Potentially Dangerous Download' popup when opening links",
        now.file,
        |_| SETTINGS.change(|settings| settings.file = !settings.file),
    );
}
