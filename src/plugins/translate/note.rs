//! The translation below a message.
use super::{
    ICON,
    service::{self, Translation},
    settings::settings,
};
use crate::{
    api::{
        App,
        messages::{Accessory, Link, Message, Place},
    },
    ui,
};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

/// What is below a message.
pub(super) enum Shown {
    /// How far along its translation is.
    Progress(String),
    Done(Translation),
    Failed(String),
}

pub(super) static SHOWN: LazyLock<Mutex<HashMap<u64, Shown>>> = LazyLock::new(Mutex::default);

pub(super) fn shown() -> MutexGuard<'static, HashMap<u64, Shown>> {
    SHOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What `message` says: its own text, that of the message it forwards, or what
/// AutoMod stopped.
pub(super) fn content(message: &Message) -> Option<&str> {
    let json = &message.json;
    let automod = json["embeds"].as_array().and_then(|embeds| {
        embeds
            .iter()
            .find(|embed| embed["type"] == "auto_moderation_message")
    });
    [
        json["content"].as_str(),
        json["message_snapshots"][0]["message"]["content"].as_str(),
        automod.and_then(|embed| embed["description"].as_str()),
    ]
    .into_iter()
    .flatten()
    .find(|text| !text.trim().is_empty())
}

/// Translates `message` and shows it below, unless that is under way.
pub(super) fn begin(message: &Message, app: &App) {
    let (Some(text), id) = (content(message).map(str::to_owned), message.id) else {
        return;
    };
    {
        let mut shown = shown();
        if matches!(shown.get(&id), Some(Shown::Progress(_))) {
            return;
        }
        shown.insert(id, Shown::Progress("Translating…".into()));
    }
    std::thread::spawn(move || {
        let progress = |status: &str| {
            shown().insert(id, Shown::Progress(status.to_owned()));
        };
        let translated = std::panic::catch_unwind(|| service::translate(true, &text, &progress));
        let end = match translated {
            Ok(Ok(translation)) => Shown::Done(translation),
            Ok(Err(error)) => Shown::Failed(error),
            Err(_) => Shown::Failed("Translation failed. Try again.".into()),
        };
        shown().insert(id, end);
    });
    app.redraw_message(id);
}

pub(super) fn note(message: &Message) -> Option<Accessory> {
    if !settings().enabled {
        return None;
    }
    let shown = shown();
    let state = shown.get(&message.id)?;
    let (text, around) = match state {
        Shown::Progress(status) => (status, None),
        Shown::Failed(error) => (error, Some(["(", ")"])),
        Shown::Done(Translation { text, from }) => {
            let before = ui::keep(&format!("(translated from {from} - "));
            (text, Some([before, ")"]))
        }
    };
    Some(Accessory {
        text: ui::keep(text),
        icon: Some(ICON),
        place: Place::Apart,
        italic: true,
        link: around.map(|around| Link {
            around,
            label: "Dismiss",
            press: dismiss,
        }),
        changing: matches!(state, Shown::Progress(_)),
    })
}

pub(super) fn dismiss(id: u64, app: &App) {
    shown().remove(&id);
    app.redraw_message(id);
}
