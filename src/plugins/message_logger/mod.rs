//! Messages that were on screen stay when they are deleted, in red, and show what they said before an edit.
//! Nothing is written to disk.
mod deleted;
mod events;
mod groups;
mod history;
mod log;
mod look;
mod menu;
mod page;
mod settings;
#[cfg(test)]
mod tests;
mod time;

use crate::{
    api::{
        self, flux,
        menus::{self, Menu},
        messages::{self},
        texts, theme, user,
        views::{self, View},
    },
    plugins::{Controls, Plugin},
    ui::kit,
};
use deleted::Keeper;
use events::{learn, logged};
use log::log;
use look::{above, attachments, collapsed, embeds, highlighted, look, stickers};
use menu::{channel_items, items};
use page::draw;
use settings::SETTINGS;
use std::sync::atomic::{AtomicBool, Ordering};

const NAME: &str = "MessageLogger";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Temporarily logs deleted and edited messages.",
    required: false,
    lines: None,
    patches: &[&deleted::PATCH, &groups::PATCH],
    needs: &[
        &flux::PATCH,
        &menus::PATCH,
        &texts::PATCH,
        &theme::PATCH,
        &user::CLIENTS,
        &user::PATCH,
        &views::GRAY,
        &views::STICKERS,
    ],
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(draw),
};

static READY: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    api::install()?;
    if !deleted::ready() {
        return Err("deleted messages cannot be kept on this build".into());
    }
    if !texts::ready() {
        crate::log::line(format_args!("Edits cannot be shown on this build."));
    }
    flux::intercept(|event| {
        learn(event);
        flux::Action::Pass
    });
    deleted::keep(Keeper { wants, kept });
    messages::restyle(look);
    texts::above(above);
    texts::on_edited(history::wanted, history::open);
    groups::collapse(collapsed);
    views::patch(View::Attachments, attachments);
    views::patch(View::Embeds, embeds);
    views::patch(View::Stickers, stickers);
    // A deleted message has no buttons.
    texts::without_buttons(|id| SETTINGS.get().enabled && highlighted(&log(), id));
    menus::patch(Menu::Message, items);
    for menu in [Menu::Channel, Menu::GroupDm, Menu::Dm] {
        menus::patch(menu, channel_items);
    }
    READY.store(true, Ordering::Release);
    Ok(())
}

/// Whether to keep the message `id` if it is deleted: one that was on screen, and not
/// only there for the user.
fn wants(_channel: u64, id: u64) -> bool {
    const EPHEMERAL: u64 = 1 << 6;
    let settings = SETTINGS.get();
    settings.enabled
        && settings.log_deletes
        && log().seen.get(&id).is_some_and(|message| {
            let flags = message["flags"].as_u64().unwrap_or_default();
            flags & EPHEMERAL == 0 && logged(message, &settings)
        })
}

/// Has a message that was deleted drawn as such.
fn kept(_channel: u64, id: u64) {
    let message = {
        let mut log = log();
        if !log.seen.contains_key(&id) || !log.deleted.insert(id) {
            return;
        }
        log.seen.get(&id).cloned()
    };
    let Some(mut message) = message else {
        return;
    };
    messages::changed(id);
    // Discord draws nothing for an update that changes nothing. This flag is none of its.
    const DELETED: u64 = 1 << 40;
    let flags = message["flags"].as_u64().unwrap_or_default();
    message["flags"] = (flags | DELETED).into();
    if let Err(error) = flux::dispatch("MESSAGE_UPDATE", &message) {
        crate::log::line(format_args!(
            "A deleted message shows as such later: {error}"
        ));
    }
}
