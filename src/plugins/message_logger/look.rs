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
};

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
    let settings = SETTINGS.get().clone();
    if !settings.enabled {
        return Colors::default();
    }
    let mut log = log();
    let edits = settings.log_edits && logged(&message.json, &settings);
    log.note(message.id, &message.json, edits);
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
    let settings = SETTINGS.get().clone();
    if !settings.enabled || !settings.inline_edits {
        return Vec::new();
    }
    let log = log();
    let edits = log.edits.get(&message).into_iter().flatten();
    let texts = edits.map(|edit| Before {
        content: edit.content.clone(),
        about: when(&edit.at).unwrap_or_else(|| edit.at.clone()),
    });
    texts.collect()
}
