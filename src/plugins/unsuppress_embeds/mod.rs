//! Adds a message context menu action to suppress or unsuppress embeds.
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        App,
        http::{self, Request},
        menus::{self, Item, Menu, Target},
        messages,
    },
    plugins::{CREDIT_HELIUM, Controls, Plugin},
};
use serde_json::{Value, json};
use settings::SETTINGS;

pub(super) const EMBED_SUPPRESSED: u64 = 1 << 2;
pub(super) const ICON_VISIBLE: &str = "waveycord-image-visible";
pub(super) const ICON_INVISIBLE: &str = "waveycord-image-invisible";

pub const PLUGIN: Plugin = Plugin {
    name: "UnsuppressEmbeds",
    description: "Allows you to unsuppress embeds in messages",
    credit: CREDIT_HELIUM,
    needs: &[&menus::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    menus::patch(Menu::Message, |target| {
        if !SETTINGS.get().enabled {
            return Vec::new();
        }
        let Some(message) = messages::get(target.id) else {
            return Vec::new();
        };
        menu_item(&message.json).into_iter().collect()
    });
    Ok(())
}

pub(super) fn toggled_flags(flags: u64) -> u64 {
    if (flags & EMBED_SUPPRESSED) != 0 {
        flags & !EMBED_SUPPRESSED
    } else {
        flags | EMBED_SUPPRESSED
    }
}

pub(super) fn has_embeds(json: &Value) -> bool {
    json["embeds"]
        .as_array()
        .is_some_and(|embeds| !embeds.is_empty())
}

pub(super) fn has_snapshot_embeds(json: &Value) -> bool {
    json["message_snapshots"]
        .as_array()
        .is_some_and(|snapshots| {
            snapshots.iter().any(|snapshot| {
                snapshot["message"]["embeds"]
                    .as_array()
                    .is_some_and(|embeds| !embeds.is_empty())
            })
        })
}

pub(super) fn menu_item(json: &Value) -> Option<Item> {
    let flags = json["flags"].as_u64().unwrap_or(0);
    let is_suppressed = (flags & EMBED_SUPPRESSED) != 0;
    if !is_suppressed && !has_embeds(json) && !has_snapshot_embeds(json) {
        return None;
    }
    Some(Item {
        id: "unsuppress-embeds",
        label: if is_suppressed {
            "Unsuppress Embeds"
        } else {
            "Suppress Embeds"
        },
        icon: Some(if is_suppressed {
            ICON_VISIBLE
        } else {
            ICON_INVISIBLE
        }),
        danger: !is_suppressed,
        click,
    })
}

fn click(target: Target, _app: &App) {
    let Some(message) = messages::get(target.id) else {
        return;
    };
    let Some(channel_id) = message.json["channel_id"].as_str() else {
        return;
    };
    let flags = message.json["flags"].as_u64().unwrap_or(0);
    let new_flags = toggled_flags(flags);
    http::send(
        Request {
            method: "PATCH",
            path: format!("/channels/{channel_id}/messages/{}", target.id),
            body: Some(json!({ "flags": new_flags })),
        },
        |res| {
            if let Err(e) = res {
                crate::log::line(format_args!("UnsuppressEmbeds failed: {e}"));
            }
        },
    );
}
