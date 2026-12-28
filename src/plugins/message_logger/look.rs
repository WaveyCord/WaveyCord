//! How logged messages look.
use super::{
    events::logged,
    log::{Log, log},
    settings::{SETTINGS, STYLES},
    time::when,
};
use crate::api::{
    messages::{Colors, Message},
    texts::Before,
    theme::{Tint, Var},
    views::Draw,
};
use serde_json::Value;

/// What red text sets.
pub(super) const DANGER: Var = Var("status-danger", 0xF047_47FF);

pub(super) const RED: Var = Var("red-460", 0xBE35_35FF);

pub(super) static RED_TEXT: Tint = &[
    ("text-default", DANGER),
    ("interactive-icon-default", DANGER),
    ("text-muted", DANGER),
    ("embed-title", RED),
    ("text-link", RED),
    ("text-strong", RED),
];

/// `hsl(0 85% 61% / 15%)`, behind the message.
pub(super) const RED_OVERLAY: u32 = 0xF047_4726;

/// Whether a message is deleted and looks like it.
pub(super) fn highlighted(log: &Log, id: u64) -> bool {
    log.deleted.contains(&id) && !log.plain.contains(&id)
}

/// Remembers a message that is about to be drawn, and has a deleted one stand out.
pub(super) fn look(message: &Message) -> Colors {
    let settings = SETTINGS.get();
    if !settings.enabled {
        return Colors::default();
    }
    let mut log = log();
    log.note_with(message.id, &message.json, || {
        settings.log_edits && logged(&message.json, &settings)
    });
    if !highlighted(&log, message.id) {
        return Colors::default();
    }
    if settings.delete_style == STYLES[1].0 {
        return Colors {
            background: Some(RED_OVERLAY),
            ..Colors::default()
        };
    }
    Colors {
        tint: Some(RED_TEXT),
        ..Colors::default()
    }
}

/// What a message said before, which goes above what it says now.
pub(super) fn above(message: u64) -> Vec<Before> {
    {
        let settings = SETTINGS.get();
        if !settings.enabled || !settings.inline_edits {
            return Vec::new();
        }
    }
    let log = log();
    let edits = log.edits.get(&message).into_iter().flatten();
    let texts = edits.map(|edit| Before {
        content: edit.content.clone(),
        about: when(&edit.at).unwrap_or_else(|| edit.at.clone()),
    });
    texts.collect()
}

/// Has the media of a deleted message gray, where nothing but media is in the way of it.
fn grayed(message: u64, plain: fn(&Value) -> bool) -> Draw {
    if !SETTINGS.get().enabled {
        return Draw::Keep;
    }
    let log = log();
    let gray = highlighted(&log, message) && log.seen.get(&message).is_some_and(plain);
    if gray { Draw::Gray } else { Draw::Keep }
}

/// Images and videos. A file has text, which is red.
pub(super) fn attachments(message: u64) -> Draw {
    grayed(message, |message| {
        let shows = |one: &Value| {
            let kind = one["content_type"].as_str().unwrap_or_default();
            kind.starts_with("image/") || kind.starts_with("video/")
        };
        message["attachments"]
            .as_array()
            .is_some_and(|all| all.iter().all(shows))
    })
}

/// Links that show as an image or a GIF. Other embeds have text, which is red.
pub(super) fn embeds(message: u64) -> Draw {
    grayed(message, |message| {
        let shows = |one: &Value| matches!(one["type"].as_str(), Some("image" | "gifv"));
        message["embeds"]
            .as_array()
            .is_some_and(|all| all.iter().all(shows))
    })
}

pub(super) fn stickers(message: u64) -> Draw {
    grayed(message, |_| true)
}

/// Whether a message goes in the line that Discord collapses deleted ones into.
pub(super) fn collapsed(message: u64) -> bool {
    let settings = SETTINGS.get();
    settings.enabled && settings.collapse_deleted && log().deleted.contains(&message)
}
