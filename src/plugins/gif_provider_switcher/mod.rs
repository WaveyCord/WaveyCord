//! Asks another provider for GIFs.
mod page;
mod requests;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::http,
    plugins::{Controls, Plugin},
    ui::kit,
};
use page::draw;
use requests::outgoing;
use settings::SETTINGS;
use std::sync::atomic::{AtomicBool, Ordering};

const NAME: &str = "GifProviderSwitcher";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Allows you to use Tenor or Giphy GIF search instead of Klipy",
    required: false,
    lines: None,
    needs: &[],
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

static READY: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    crate::api::install()?;
    http::intercept(outgoing);
    READY.store(true, Ordering::Release);
    Ok(())
}
