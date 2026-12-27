//! Hides the attachments, embeds, stickers and emojis of chosen messages, and of messages
//! that contain a keyword.
mod emojis;
mod keywords;
mod media;
mod parts;
mod state;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        self, App,
        menus::{self, Item, Menu, Target},
        messages::{self, Accessory, Button, Look, Message, Place},
        views::{self, Draw, View},
    },
    plugins::{Controls, Plugin},
};
pub use keywords::{edit_keywords, keywords};
use media::with_media;
use parts::Part;
use state::{MAX_CHOICES, hidden, save, shown_on, state};
use std::sync::atomic::{AtomicBool, Ordering};

/// The icons for showing media and for hiding it.
const VISIBLE: &str = "waveycord-image-visible";
const INVISIBLE: &str = "waveycord-image-invisible";

pub const PLUGIN: Plugin = Plugin {
    name: "HideMedia",
    description: "Hide attachments, embeds, stickers and emojis for individual messages via hover button",
    required: false,
    lines: None,
    patches: &[&parts::PATCH],
    needs: &[&menus::PATCH, &views::STICKERS],
    start: Some(start),
    controls: Some(&Controls {
        ready,
        enabled,
        switch,
        settings: Some(edit_keywords),
    }),
    page: None,
};

/// What shows in place of hidden media.
const NOTE: &str = "Media Hidden";

static READY: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    api::install()?;
    // The note takes the place of the media, once: that of the attachments, else
    // of the embeds, else below what has neither.
    views::patch(View::Attachments, |message| replace(message, true));
    views::patch(View::Embeds, |message| {
        replace(
            message,
            with_media(message, |media| media.attachments) == Some(false),
        )
    });
    messages::strip_components(|message| hidden(message.id));
    // Kept, as loading a sticker again takes a moment.
    views::patch(View::Stickers, |message| {
        if hidden(message) {
            Draw::Unseen
        } else {
            Draw::Keep
        }
    });
    parts::hide(Part::Line, |message| {
        hidden(message) && with_media(message, |media| media.has_text) == Some(false)
    });
    parts::hide(Part::Emojis, hidden);
    messages::add_accessory(|message| {
        let alone =
            with_media(message.id, |media| !media.attachments && !media.embeds) == Some(true);
        (alone && hidden(message.id)).then(|| Accessory {
            text: NOTE,
            icon: None,
            place: place(message),
            italic: true,
            link: None,
            changing: false,
        })
    });
    messages::add_button(Button {
        id: "waveycord-hide-media",
        look: |message| {
            let hidden = shown_on(message.id)?;
            Some(Look {
                icon: if hidden { VISIBLE } else { INVISIBLE },
                label: label(hidden),
            })
        },
        click: |message, app| toggle(message.id, app),
    });
    menus::patch(Menu::Message, |target| {
        let item = shown_on(target.id).map(|hidden| Item {
            id: "waveycord-hide-media",
            label: label(hidden),
            icon: Some(if hidden { VISIBLE } else { INVISIBLE }),
            danger: false,
            click: |target: Target, app| toggle(target.id, app),
        });
        item.into_iter().collect()
    });
    READY.store(true, Ordering::Release);
    Ok(())
}

/// Where the note goes on a hidden message that has only stickers, emojis or
/// components besides its text.
fn place(message: &Message) -> Place {
    if with_media(message.id, |media| media.has_text) == Some(true) {
        return Place::Apart;
    }
    // These show below the text, where the note would cover them.
    let more = ["reactions", "poll", "thread"].iter().any(|&name| {
        let shown = &message.json[name];
        !shown.is_null() && shown.as_array().is_none_or(|list| !list.is_empty())
    });
    // The line above a reply or a command's answer makes it tall enough without an empty one.
    let headed = matches!(message.json["type"].as_u64(), Some(19 | 20 | 23));
    if more || headed {
        Place::Below
    } else {
        Place::Within
    }
}

/// How a view of `message`'s media draws, with the note where it is `noted`.
fn replace(message: u64, noted: bool) -> Draw {
    match (hidden(message), noted) {
        (false, _) => Draw::Keep,
        (true, true) => Draw::Text(NOTE),
        (true, false) => Draw::Nothing,
    }
}

fn label(hidden: bool) -> &'static str {
    if hidden { "Show Media" } else { "Hide Media" }
}

pub fn ready() -> bool {
    READY.load(Ordering::Acquire)
}

fn toggle(id: u64, app: &App) {
    let hidden = hidden(id);
    let mut state = state();
    state.choices.insert(id, !hidden);
    while state.choices.len() > MAX_CHOICES {
        state.choices.pop_first();
    }
    let lines = state
        .choices
        .iter()
        .map(|(id, hidden)| format!("{id} {}\n", if *hidden { "hidden" } else { "shown" }))
        .collect::<String>();
    drop(state);
    if let Err(error) = save("messages.txt", &lines) {
        eprintln!("[waveycord] HideMedia could not save: {error}");
    }
    app.redraw_message(id);
}

pub fn enabled() -> bool {
    state().enabled
}

/// Turns the plugin on or off, keeping its keywords and choices.
pub fn switch() {
    let mut state = state();
    state.enabled = !state.enabled;
    if let Err(error) = save("switch.txt", if state.enabled { "on\n" } else { "off\n" }) {
        eprintln!("[waveycord] HideMedia could not save: {error}");
    }
}
