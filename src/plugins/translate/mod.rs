//! Translates messages below them, and the user's own as they are sent.
mod ai;
mod languages;
mod note;
mod page;
mod sending;
mod service;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        self, composer, http,
        menus::{self, Item, Menu, Target},
        messages::{self, Button, Look},
    },
    plugins::{Controls, Plugin},
    ui::{self, kit},
};
use note::{begin, content, note};
use sending::{outgoing, sending};
use settings::{change, settings};
use std::sync::atomic::{AtomicBool, Ordering};

const NAME: &str = "Translate";

const ICON: &str = "waveycord-translate";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Translate messages with Google Translate, DeepL, Kagi, AI or a mix of providers.",
    required: false,
    lines: None,
    patches: &[],
    needs: &[&composer::PATCH, &menus::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || settings().enabled,
        switch: || change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(page::draw),
};

static READY: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    api::install()?;
    messages::add_button(Button {
        id: "waveycord-translate",
        look: |message| {
            (settings().enabled && content(message).is_some()).then_some(Look {
                icon: ICON,
                label: "Translate",
            })
        },
        click: |message, app| begin(message, app),
    });
    menus::patch(Menu::Message, |target| {
        let there = messages::get(target.id).is_some_and(|message| content(&message).is_some());
        let item = (settings().enabled && there).then_some(Item {
            id: "waveycord-translate",
            label: "Translate",
            icon: Some(ICON),
            danger: false,
            click: |target: Target, app| {
                if let Some(message) = messages::get(target.id) {
                    begin(&message, app);
                }
            },
        });
        item.into_iter().collect()
    });
    messages::add_accessory(note);
    composer::add_button(composer::Button {
        id: "waveycord-translate-bar",
        look: || {
            let settings = settings();
            settings.enabled.then(|| composer::Look {
                icon: ICON,
                label: "Translate your messages before sending",
                on: settings.automatic,
                status: sending().last().map(|(_, status)| ui::keep(status)),
            })
        },
        click: |_| change(|settings| settings.automatic = !settings.automatic),
    });
    http::intercept(outgoing);
    READY.store(true, Ordering::Release);
    Ok(())
}
