//! Shows below a voice connection's channel for how long the user has been in it.
mod call;
mod format;
mod page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        flux::{self, Action},
        voice::{self, Clock},
    },
    plugins::{Controls, Plugin},
    ui::kit,
};
use format::duration;
use page::draw;
use settings::{FORMATS, SETTINGS};

const NAME: &str = "CallTimer";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Adds a timer to vcs",
    required: false,
    lines: None,
    start: Some(start),
    controls: Some(&Controls {
        ready: voice::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

fn start() -> Result<(), String> {
    crate::api::install()?;
    flux::intercept(|event| {
        call::hear(event);
        Action::Pass
    });
    voice::below_channel(|| {
        let settings = SETTINGS.get();
        settings.enabled.then(|| {
            let since = call::since();
            let seconds = call::now().saturating_sub(since) / 1000;
            Clock {
                since,
                text: duration(seconds, settings.format == FORMATS[1].0),
            }
        })
    });
    Ok(())
}
