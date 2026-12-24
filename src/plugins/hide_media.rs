//! A native take on Vencord's HideMedia (GPL-3.0-or-later): hides the
//! attachments, embeds and stickers of chosen messages, and of messages that
//! contain a keyword.
use super::{Author, Plugin, Status};
use crate::api::{
    self, App,
    menus::{self, Item, Menu, Target},
    messages::{self, Accessory, Button, Look, Message},
    modal::{self, Prompt},
    views::{self, Draw, View},
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    env, fs, io,
    path::PathBuf,
    rc::{Rc, Weak},
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

pub const PLUGIN: Plugin = Plugin {
    id: "hide-media",
    name: "HideMedia",
    description: "Hide attachments and embeds for individual messages via hover button",
    authors: &[
        Author { name: "Ven", id: 0 },
        Author {
            name: "c0nnorgg",
            id: 0,
        },
    ],
    required: false,
    status: Status::NativeAdapter,
    start: Some(start),
};

/// What Vencord shows in place of hidden media.
const NOTE: &str = "Media Hidden";
/// The most messages whose shown or hidden state is remembered.
const MAX_CHOICES: usize = 5000;
/// The keys of a message's media whose text keywords are looked for in.
const TEXT_KEYS: [&str; 8] = [
    "filename",
    "title",
    "description",
    "name",
    "value",
    "text",
    "url",
    "content",
];

static READY: AtomicBool = AtomicBool::new(false);
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::load()));

struct State {
    enabled: bool,
    keywords: Vec<String>,
    /// Counts keyword changes, so messages know to look again.
    revision: u64,
    /// Messages the user hid (`true`) or showed (`false`) by hand.
    choices: BTreeMap<u64, bool>,
}

/// A message as it was read, and its media, if any.
type Reading = (Weak<Message>, Option<Media>);

thread_local! {
    /// Messages with media, and the reading of the message each is from.
    static MEDIA: RefCell<HashMap<u64, Reading>> = RefCell::default();
}

/// One message with media.
struct Media {
    /// Whether the message says something besides its media.
    has_text: bool,
    /// Whether it, or a message it forwards, has any of these.
    attachments: bool,
    embeds: bool,
    /// What keywords are looked for in, lowercase.
    text: String,
    /// Whether a keyword matched, as of a keyword revision.
    matched: Option<(u64, bool)>,
}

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
    messages::strip_stickers_and_components(|message| hidden(message.id));
    messages::add_accessory(|message| {
        let alone =
            with_media(message.id, |media| !media.attachments && !media.embeds) == Some(true);
        (alone && hidden(message.id)).then(|| Accessory {
            text: NOTE,
            spaced: with_media(message.id, |media| media.has_text) == Some(true),
        })
    });
    messages::add_button(Button {
        id: "waveycord-hide-media",
        look: |message| {
            let hidden = shown_on(message.id)?;
            Some(Look {
                icon: if hidden { "Eye" } else { "EyeSlash" },
                label: label(hidden),
            })
        },
        click: |message, app| toggle(message.id, app),
    });
    menus::patch(Menu::Message, |target| {
        let item = shown_on(target.id).map(|hidden| Item {
            id: "waveycord-hide-media",
            label: label(hidden),
            icon: Some(if hidden { "Eye" } else { "EyeSlash" }),
            danger: false,
            click: |target: Target, app| toggle(target.id, app),
        });
        item.into_iter().collect()
    });
    READY.store(true, Ordering::Release);
    Ok(())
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

impl Media {
    /// Reads `message`, if it or a message it forwards has media.
    fn read(message: &serde_json::Value) -> Option<Self> {
        const MEDIA: [&str; 4] = ["attachments", "embeds", "sticker_items", "components"];
        let forwarded = message["message_snapshots"].as_array();
        let mut text = String::new();
        let mut found = false;
        let (mut attachments, mut embeds) = (false, false);
        for message in std::iter::once(message)
            .chain(forwarded.into_iter().flatten().map(|item| &item["message"]))
        {
            text.push('\n');
            text.push_str(message["content"].as_str().unwrap_or_default());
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
        Some(Self {
            has_text: !message["content"].as_str().unwrap_or_default().is_empty(),
            attachments,
            embeds,
            text: text.to_lowercase(),
            matched: None,
        })
    }
}

fn gather(value: &serde_json::Value, text: &mut String) {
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
fn with_media<T>(id: u64, run: impl FnOnce(&mut Media) -> T) -> Option<T> {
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

/// Whether message `id`'s media is hidden: as chosen by hand, else by keyword.
fn hidden(id: u64) -> bool {
    with_media(id, |media| state().hidden(id, media)) == Some(true)
}

/// Whether message `id`'s media is hidden, or `None` where nothing can be.
fn shown_on(id: u64) -> Option<bool> {
    if !enabled() {
        return None;
    }
    with_media(id, |media| state().hidden(id, media))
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

/// Asks for the keywords in Discord's own modal.
pub fn edit_keywords(app: &App) {
    modal::ask(
        Prompt {
            title: "HideMedia Keywords",
            description: "Media is hidden in messages containing these words. Separate them \
                          with commas, and end one with * to match longer words too.",
            placeholder: "spoiler, spider*",
            value: keywords(),
            save: |text, app| {
                set_keywords(text);
                app.redraw_messages();
            },
        },
        app,
    );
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

pub fn keywords() -> String {
    state().keywords.join(", ")
}

/// Takes over `text`'s comma-separated keywords.
fn set_keywords(text: &str) {
    let mut state = state();
    state.keywords = parse(text);
    state.revision += 1;
    if let Err(error) = save("keywords.txt", &(state.keywords.join("\n") + "\n")) {
        eprintln!("[waveycord] HideMedia could not save: {error}");
    }
}

fn parse(text: &str) -> Vec<String> {
    let mut keywords = Vec::new();
    for keyword in text.split([',', '\n']) {
        let keyword = keyword.trim().to_lowercase();
        if !keyword.trim_matches('*').is_empty() && !keywords.contains(&keyword) {
            keywords.push(keyword);
        }
    }
    keywords
}

/// Whether lowercase `text` has `keyword` as a word of its own. A `*` at an end
/// lets the word go on there. Scripts without letter case match anywhere.
fn matches(text: &str, keyword: &str) -> bool {
    let word = keyword.trim_matches('*');
    let part_of_word = |c: char| c.is_lowercase() || c.is_ascii_digit();
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        (keyword.starts_with('*') || !before.is_some_and(part_of_word))
            && (keyword.ends_with('*') || !after.is_some_and(part_of_word))
    })
}

impl State {
    fn load() -> Self {
        let read = |name: &str| {
            directory()
                .and_then(|directory| fs::read_to_string(directory.join(name)))
                .unwrap_or_default()
        };
        Self {
            enabled: read("switch.txt").trim() != "off",
            keywords: parse(&read("keywords.txt")),
            revision: 0,
            choices: read("messages.txt")
                .lines()
                .filter_map(|line| {
                    let (id, state) = line.split_once(' ')?;
                    Some((id.parse().ok()?, state == "hidden"))
                })
                .collect(),
        }
    }

    fn hidden(&self, id: u64, media: &mut Media) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(&hidden) = self.choices.get(&id) {
            return hidden;
        }
        match media.matched {
            Some((revision, matched)) if revision == self.revision => matched,
            _ => {
                let matched = self
                    .keywords
                    .iter()
                    .any(|keyword| matches(&media.text, keyword));
                media.matched = Some((self.revision, matched));
                matched
            }
        }
    }
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn directory() -> io::Result<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => {
            PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?)
                .join(".config")
        }
    };
    Ok(base.join("waveycord-mod/hide-media"))
}

/// Replaces file `name` whole, so a crash cannot leave half of it.
fn save(name: &str, contents: &str) -> io::Result<()> {
    let directory = directory()?;
    fs::create_dir_all(&directory)?;
    let partial = directory.join(format!("{name}.partial"));
    fs::write(&partial, contents)?;
    fs::rename(partial, directory.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Option<Media> {
        Media::read(&serde_json::from_str(json).unwrap())
    }

    #[test]
    fn keywords_match_whole_words_unless_starred() {
        assert!(matches("my cat.png", "cat"));
        assert!(matches("my_cat_2", "cat"));
        assert!(!matches("category", "cat"));
        assert!(matches("category", "cat*"));
        assert!(!matches("bobcat", "cat*"));
        assert!(matches("bobcat", "*cat"));
        assert!(matches("والقطة", "قط"));
        assert_eq!(
            parse(" Cat, dog\nCAT, *, ,big spider"),
            ["cat", "dog", "big spider"]
        );
    }

    #[test]
    fn messages_hide_by_keyword_until_chosen_by_hand() {
        let json = r#"{"id":"7","content":"Look","attachments":[{"filename":"Spider.PNG"}],
            "embeds":[{"author":{"name":"Bob"},"fields":[{"name":"a","value":"Snake"}]}]}"#;
        let mut found = read(json).unwrap();
        assert!(found.has_text && found.attachments && found.embeds);
        for word in ["look", "spider", "bob", "snake"] {
            assert!(matches(&found.text, word), "{word}");
        }
        let mut state = State {
            enabled: true,
            keywords: vec!["snake".into()],
            revision: 0,
            choices: BTreeMap::new(),
        };
        assert!(state.hidden(7, &mut found));
        state.keywords.clear();
        state.revision += 1;
        assert!(!state.hidden(7, &mut found));
        state.choices.insert(7, true);
        assert!(state.hidden(7, &mut found));
        state.enabled = false;
        assert!(!state.hidden(7, &mut found));
    }

    #[test]
    fn only_messages_with_media_are_read() {
        let forwarded = r#"{"id":"7","content":"","message_snapshots":[{"message":
            {"content":"Hi","attachments":[{"filename":"spider.png"}]}}]}"#;
        let found = read(forwarded).unwrap();
        assert!(matches(&found.text, "spider") && !found.has_text);
        assert!(read(r#"{"id":"7","content":"Hi","embeds":[]}"#).is_none());
    }
}
