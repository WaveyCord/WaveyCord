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
        composer,
        menus::{self, Item, Menu, Target},
        messages::{self, Button, Look},
        send,
    },
    plugins::{Controls, Plugin},
    ui,
};
use note::{begin, content, note};
use sending::{outgoing, sending};
use settings::{change, settings};

const ICON: &str = "waveycord-translate";

pub const PLUGIN: Plugin = Plugin {
    name: "Translate",
    description: "Translate messages with Google Translate, DeepL, Kagi, AI or a mix of providers.",
    needs: &[&composer::PATCH, &menus::PATCH, &send::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        enabled: || settings().enabled,
        switch: || change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(page::draw),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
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
    send::intercept(outgoing);
    Ok(())
}
