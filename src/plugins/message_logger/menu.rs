//! What the context menus have for logged messages.
use super::{log::log, settings::SETTINGS};
use crate::api::{
    App, flux,
    menus::{Item, Target},
};
use serde_json::json;

pub(super) fn item(
    id: &'static str,
    label: &'static str,
    danger: bool,
    click: fn(Target, &App),
) -> Item {
    Item {
        id,
        label,
        icon: None,
        danger,
        click,
    }
}

pub(super) fn items(target: Target) -> Vec<Item> {
    if !SETTINGS.get().enabled {
        return Vec::new();
    }
    let log = log();
    let deleted = log.deleted.contains(&target.id);
    if !deleted && !log.edits.contains_key(&target.id) {
        return Vec::new();
    }
    let toggle = item("ml-toggle-style", "Toggle Deleted Highlight", false, toggle);
    let remove = item("ml-remove-history", "Remove Message History", true, remove);
    deleted
        .then_some(toggle)
        .into_iter()
        .chain([remove])
        .collect()
}

pub(super) fn channel_items(target: Target) -> Vec<Item> {
    if !SETTINGS.get().enabled || log().of_channel(target.id).is_empty() {
        return Vec::new();
    }
    vec![item(
        "vc-ml-clear-channel",
        "Clear Message Log",
        true,
        clear_channel,
    )]
}

pub(super) fn toggle(target: Target, app: &App) {
    let mut log = log();
    if !log.plain.remove(&target.id) {
        log.plain.insert(target.id);
    }
    drop(log);
    app.redraw_message(target.id);
}

/// Lets go of a deleted message, which Discord then deletes as it would have, or of
/// what a message said before.
pub(super) fn remove(target: Target, app: &App) {
    let deleted = log().clear(target.id);
    let Some(message) = deleted else {
        app.redraw_message(target.id);
        return;
    };
    let event = json!({ "id": target.id.to_string(), "channel_id": message["channel_id"] });
    if let Err(error) = flux::dispatch("MESSAGE_DELETE", &event) {
        eprintln!("[waveycord] A deleted message could not be removed: {error}");
    }
}

pub(super) fn clear_channel(target: Target, app: &App) {
    let logged = log().of_channel(target.id);
    for id in logged {
        remove(Target { id, ..target }, app);
    }
}
