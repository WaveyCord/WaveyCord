//! What media and text a message has.
use super::emojis::without_emojis;
use crate::api::messages::{self, Message};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

/// The keys of a message's media whose text keywords are looked for in.
pub(super) const TEXT_KEYS: [&str; 8] = [
    "filename",
    "title",
    "description",
    "name",
    "value",
    "text",
    "url",
    "content",
];

/// A message as it was read, and its media, if any.
pub(super) type Reading = (Weak<Message>, Option<Media>);

thread_local! {
    /// Messages with media, and the reading of the message each is from.
    pub(super) static MEDIA: RefCell<HashMap<u64, Reading>> = RefCell::default();
}

/// One message with media.
pub(super) struct Media {
    /// Whether the message says something besides its media.
    pub(in crate::plugins) has_text: bool,
    /// Whether it, or a message it forwards, has any of these.
    pub(in crate::plugins) attachments: bool,
    pub(in crate::plugins) embeds: bool,
    /// What keywords are looked for in, lowercase.
    pub(in crate::plugins) text: String,
    /// Whether a keyword matched, as of a keyword revision.
    pub(in crate::plugins) matched: Option<(u64, bool)>,
}

impl Media {
    /// Reads `message`, if it or a message it forwards has media.
    pub(in crate::plugins) fn read(message: &serde_json::Value) -> Option<Self> {
        const MEDIA: [&str; 4] = ["attachments", "embeds", "sticker_items", "components"];
        let forwarded = message["message_snapshots"].as_array();
        let mut text = String::new();
        let mut found = false;
        let (mut attachments, mut embeds) = (false, false);
        for message in std::iter::once(message)
            .chain(forwarded.into_iter().flatten().map(|item| &item["message"]))
        {
            text.push('\n');
            let content = message["content"].as_str().unwrap_or_default();
            text.push_str(content);
            found |= without_emojis(content).is_some();
            let has = |field: &str| {
                message[field]
                    .as_array()
                    .is_some_and(|items| !items.is_empty())
            };
            attachments |= has("attachments");
            embeds |= has("embeds");
            for item in MEDIA
                .iter()
                .filter_map(|field| message[field].as_array())
                .flatten()
            {
                found = true;
                gather(item, &mut text);
            }
        }
        if !found {
            return None;
        }
        let content = message["content"].as_str().unwrap_or_default();
        let words = without_emojis(content);
        Some(Self {
            has_text: !words.as_deref().unwrap_or(content).trim().is_empty(),
            attachments,
            embeds,
            text: text.to_lowercase(),
            matched: None,
        })
    }
}

pub(super) fn gather(value: &serde_json::Value, text: &mut String) {
    match value {
        serde_json::Value::Array(items) => items.iter().for_each(|item| gather(item, text)),
        serde_json::Value::Object(fields) => {
            for (key, value) in fields {
                match value.as_str() {
                    Some(value) if TEXT_KEYS.contains(&key.as_str()) => {
                        text.push('\n');
                        text.push_str(value);
                    }
                    _ => gather(value, text),
                }
            }
        }
        _ => {}
    }
}

/// Runs `run` on the media of the message `id`, if it has any.
pub(super) fn with_media<T>(id: u64, run: impl FnOnce(&mut Media) -> T) -> Option<T> {
    const MAX: usize = 1024;
    let message = messages::get(id)?;
    MEDIA.with_borrow_mut(|known| {
        if known.len() >= MAX && !known.contains_key(&id) {
            known.clear();
        }
        let entry = known.entry(id).or_insert_with(|| (Weak::new(), None));
        // A new reading of the message may have other media.
        if entry.0.as_ptr() != Rc::as_ptr(&message) {
            *entry = (Rc::downgrade(&message), Media::read(&message.json));
        }
        entry.1.as_mut().map(run)
    })
}
