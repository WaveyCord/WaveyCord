//! Vencord's MessageLogger (GPL-3.0-or-later) for the native client: messages that were on
//! screen stay when they are deleted, in red, and show what they said before an edit.
//! Nothing is written to disk.
use super::{Controls, Plugin};
use crate::{
    api::{
        self, App,
        deleted::{self, Keeper},
        flux,
        menus::{self, Item, Menu, Target},
        messages::{self, Colors, Message},
        texts::{self, Before},
        theme::{Tint, Var},
    },
    storage::Kept,
    ui::kit::{self, Page},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

const NAME: &str = "MessageLogger";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Temporarily logs deleted and edited messages.",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

/// How many messages are remembered, the latest drawn ones.
const MOST: usize = 2000;
/// How many earlier texts of a message are kept.
const MOST_EDITS: usize = 20;

/// `deleteStyleText.css`.
const DANGER: Var = Var("status-danger", 0xF047_47FF);
const RED: Var = Var("red-460", 0xBE35_35FF);
static RED_TEXT: Tint = &[
    ("text-default", DANGER),
    ("interactive-icon-default", DANGER),
    ("text-muted", DANGER),
    ("embed-title", RED),
    ("text-link", RED),
    ("text-strong", RED),
];
/// `deleteStyleOverlay.css`: `hsl(0 85% 61% / 15%)`.
const RED_OVERLAY: u32 = 0xF047_4726;
/// The values of the delete style and what they are called.
const STYLES: [(&str, &str); 2] = [("text", "Red text"), ("overlay", "Red overlay")];

static READY: AtomicBool = AtomicBool::new(false);
static SETTINGS: Kept<Settings> = Kept::new("message-logger");
static LOG: LazyLock<Mutex<Log>> = LazyLock::new(Mutex::default);
/// The signed-in user's id.
static SELF: AtomicU64 = AtomicU64::new(0);
/// The guild and the parent of each channel, as their ids.
static PLACES: LazyLock<Mutex<HashMap<String, [String; 2]>>> = LazyLock::new(Mutex::default);

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    delete_style: String,
    log_deletes: bool,
    log_edits: bool,
    inline_edits: bool,
    ignore_bots: bool,
    ignore_self: bool,
    ignore_users: String,
    ignore_channels: String,
    ignore_guilds: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            delete_style: STYLES[0].0.into(),
            log_deletes: true,
            log_edits: true,
            inline_edits: true,
            ignore_bots: false,
            ignore_self: false,
            ignore_users: String::new(),
            ignore_channels: String::new(),
            ignore_guilds: String::new(),
        }
    }
}

/// What a message said before an edit, and when that was.
#[derive(Clone, Debug, PartialEq)]
struct Edit {
    content: String,
    at: String,
}

#[derive(Default)]
struct Log {
    /// Messages as they were last drawn, and their ids from the oldest on.
    seen: HashMap<u64, Value>,
    order: VecDeque<u64>,
    deleted: HashSet<u64>,
    /// Deleted ones that were told not to look like it.
    plain: HashSet<u64>,
    /// Deleted ones that were let go of. They may be drawn once more before Discord has
    /// removed them, which must not have them logged again.
    gone: HashSet<u64>,
    /// What each edited message said before, the oldest first.
    edits: HashMap<u64, Vec<Edit>>,
}

impl Log {
    /// Remembers `message`, and what it said if that has changed.
    fn note(&mut self, id: u64, message: &Value, edits: bool) {
        if self.gone.contains(&id) {
            return;
        }
        let Some(before) = self.seen.get_mut(&id) else {
            self.seen.insert(id, message.clone());
            self.order.push_back(id);
            if self.order.len() > MOST {
                self.forget_oldest();
            }
            return;
        };
        if before["content"] == message["content"] {
            return;
        }
        let said = before["content"].as_str().unwrap_or_default().to_owned();
        *before = message.clone();
        if edits && !message["edited_timestamp"].is_null() && !said.is_empty() {
            let texts = self.edits.entry(id).or_default();
            texts.push(Edit {
                content: said,
                at: message["edited_timestamp"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            });
            if texts.len() > MOST_EDITS {
                texts.remove(0);
            }
        }
    }

    fn forget_oldest(&mut self) {
        if let Some(oldest) = self.order.pop_front() {
            self.seen.remove(&oldest);
            self.edits.remove(&oldest);
            self.deleted.remove(&oldest);
            self.plain.remove(&oldest);
        }
    }

    /// The messages of `channel` of which something is logged.
    fn of_channel(&self, channel: u64) -> Vec<u64> {
        let logged = self.deleted.iter().chain(self.edits.keys());
        let within = logged.filter(|id| {
            let message = self.seen.get(id);
            message.and_then(|it| it["channel_id"].as_str()?.parse().ok()) == Some(channel)
        });
        within
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect()
    }

    /// Lets go of what was logged of a message, and gives it if it was deleted.
    fn clear(&mut self, id: u64) -> Option<Value> {
        self.edits.remove(&id);
        self.plain.remove(&id);
        if !self.deleted.remove(&id) {
            return None;
        }
        // No longer known, so it is not kept again.
        self.gone.insert(id);
        self.order.retain(|known| *known != id);
        self.seen.remove(&id)
    }
}

fn log() -> MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}

fn start() -> Result<(), String> {
    api::install()?;
    if !deleted::ready() {
        return Err("deleted messages cannot be kept on this build".into());
    }
    if !texts::ready() {
        eprintln!("[waveycord] Edits cannot be shown on this build.");
    }
    flux::intercept(|event| {
        learn(event);
        flux::Action::Pass
    });
    deleted::keep(Keeper { wants, kept });
    messages::restyle(look);
    texts::above(above);
    // `messageLogger.css`: a deleted message has no buttons.
    texts::without_buttons(|id| SETTINGS.get().enabled && highlighted(&log(), id));
    menus::patch(Menu::Message, items);
    for menu in [Menu::Channel, Menu::GroupDm, Menu::Dm] {
        menus::patch(menu, channel_items);
    }
    READY.store(true, Ordering::Release);
    Ok(())
}

/// Remembers who is signed in and where channels are.
fn learn(event: &flux::Event<'_>) {
    /// Only this of an event that has all of an account in it.
    #[derive(Deserialize)]
    struct Ready {
        user: User,
    }
    #[derive(Deserialize)]
    struct User {
        id: String,
    }
    #[derive(Deserialize)]
    struct Guilds {
        guilds: Vec<Guild>,
    }
    #[derive(Deserialize)]
    struct Guild {
        id: String,
        #[serde(default)]
        channels: Vec<Channel>,
        #[serde(default)]
        threads: Vec<Channel>,
    }
    #[derive(Deserialize)]
    struct Channel {
        id: String,
        #[serde(default)]
        parent_id: Option<String>,
        #[serde(default)]
        guild_id: Option<String>,
    }
    fn place(guild: &str, channels: Vec<Channel>) {
        let mut places = PLACES.lock().unwrap_or_else(PoisonError::into_inner);
        places.extend(channels.into_iter().map(|channel| {
            let parent = channel.parent_id.unwrap_or_default();
            (channel.id, [guild.to_owned(), parent])
        }));
    }
    let guild = |guild: Guild| {
        place(&guild.id, guild.channels);
        place(&guild.id, guild.threads);
    };
    match event.name {
        "READY" => {
            if let Some(id) = event.read::<Ready>().and_then(|it| it.user.id.parse().ok()) {
                SELF.store(id, Ordering::Relaxed);
            }
            let guilds = event.read::<Guilds>().into_iter().flat_map(|it| it.guilds);
            guilds.for_each(guild);
        }
        "GUILD_CREATE" => event.read::<Guild>().into_iter().for_each(guild),
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" | "THREAD_CREATE" => {
            if let Some(channel) = event.read::<Channel>()
                && let Some(guild) = channel.guild_id.clone()
            {
                place(&guild, vec![channel]);
            }
        }
        _ => {}
    }
}

/// Vencord's `shouldIgnore`, without whether deletes or edits are logged at all.
fn ignored(message: &Value, settings: &Settings, places: &HashMap<String, [String; 2]>) -> bool {
    /// As in Vencord, any id in the text counts, however they are kept apart.
    fn lists(list: &str, id: &str) -> bool {
        !id.is_empty() && list.contains(id)
    }
    let author = message["author"]["id"].as_str().unwrap_or_default();
    let channel = message["channel_id"].as_str().unwrap_or_default();
    let [guild, parent] = places
        .get(channel)
        .map_or(["", ""], |[guild, parent]| [guild, parent]);
    let own = SELF.load(Ordering::Relaxed);
    settings.ignore_bots && message["author"]["bot"] == true
        || settings.ignore_self && author.parse() == Ok(own)
        || lists(&settings.ignore_users, author)
        || lists(&settings.ignore_channels, channel)
        || lists(&settings.ignore_channels, parent)
        || lists(&settings.ignore_guilds, guild)
}

fn logged(message: &Value, settings: &Settings) -> bool {
    let places = PLACES.lock().unwrap_or_else(PoisonError::into_inner);
    !ignored(message, settings, &places)
}

/// Whether to keep the message `id` if it is deleted: one that was on screen, and not
/// only there for the user.
fn wants(_channel: u64, id: u64) -> bool {
    const EPHEMERAL: u64 = 1 << 6;
    let settings = SETTINGS.get().clone();
    settings.enabled
        && settings.log_deletes
        && log().seen.get(&id).is_some_and(|message| {
            let flags = message["flags"].as_u64().unwrap_or_default();
            flags & EPHEMERAL == 0 && logged(message, &settings)
        })
}

/// Has a message that was deleted drawn as such.
fn kept(_channel: u64, id: u64) {
    let mut log = log();
    let Some(message) = log.seen.get(&id).cloned() else {
        return;
    };
    if log.deleted.insert(id) {
        messages::changed(id);
        // Not on this thread, which may be in the middle of the gateway's work.
        std::thread::spawn(move || {
            if let Err(error) = flux::dispatch("MESSAGE_UPDATE", &message) {
                eprintln!("[waveycord] A deleted message shows as such later: {error}");
            }
        });
    }
}

/// Whether a message is deleted and looks like it.
fn highlighted(log: &Log, id: u64) -> bool {
    log.deleted.contains(&id) && !log.plain.contains(&id)
}

/// Remembers a message that is about to be drawn, and has a deleted one look as Vencord's
/// stylesheets have it.
fn look(message: &Message) -> Colors {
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
fn above(message: u64) -> Vec<Before> {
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

/// A moment like `2026-12-25T17:32:13.67+00:00` as Discord has it in English, here:
/// `Friday, December 25, 2026 at 5:32 PM`.
fn when(moment: &str) -> Option<String> {
    let seconds = seconds(moment)?;
    // SAFETY: plain numbers, for which nothing is a value too.
    let mut here = unsafe { std::mem::zeroed::<libc::tm>() };
    // SAFETY: both are live, and it keeps neither.
    if unsafe { libc::localtime_r(&raw const seconds, &raw mut here) }.is_null() {
        return None;
    }
    said(&here)
}

fn said(here: &libc::tm) -> Option<String> {
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let day = DAYS.get(usize::try_from(here.tm_wday).ok()?)?;
    let month = MONTHS.get(usize::try_from(here.tm_mon).ok()?)?;
    let hour = (here.tm_hour + 11) % 12 + 1;
    let half = if here.tm_hour < 12 { "AM" } else { "PM" };
    Some(format!(
        "{day}, {month} {}, {} at {hour}:{:02} {half}",
        here.tm_mday,
        here.tm_year + 1900,
        here.tm_min
    ))
}

/// The seconds since 1970 of a moment in UTC, which all of Discord's are.
fn seconds(moment: &str) -> Option<i64> {
    let part = |from: usize, to: usize| moment.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let (hour, minute, second) = (part(11, 13)?, part(14, 16)?, part(17, 19)?);
    // Years start in March here, so a leap day is the last of one.
    let year = if month > 2 { year } else { year - 1 };
    let days = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = days + 365 * year + year / 4 - year / 100 + year / 400 - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

fn item(id: &'static str, label: &'static str, danger: bool, click: fn(Target, &App)) -> Item {
    Item {
        id,
        label,
        icon: None,
        danger,
        click,
    }
}

fn items(target: Target) -> Vec<Item> {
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

fn channel_items(target: Target) -> Vec<Item> {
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

fn toggle(target: Target, app: &App) {
    let mut log = log();
    if !log.plain.remove(&target.id) {
        log.plain.insert(target.id);
    }
    drop(log);
    app.redraw_message(target.id);
}

/// Lets go of a deleted message, which Discord then deletes as it would have, or of
/// what a message said before.
fn remove(target: Target, app: &App) {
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

fn clear_channel(target: Target, app: &App) {
    let logged = log().of_channel(target.id);
    for id in logged {
        remove(Target { id, ..target }, app);
    }
}

fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.select(
        "style",
        "Delete Style",
        "The style of deleted messages",
        &STYLES,
        &now.delete_style,
        |style, app| {
            SETTINGS.change(|settings| style.clone_into(&mut settings.delete_style));
            app.redraw_messages();
        },
    );
    page.toggle(
        "deletes",
        "Log Deletes",
        "Whether to log deleted messages",
        now.log_deletes,
        |_| SETTINGS.change(|settings| settings.log_deletes = !settings.log_deletes),
    );
    page.toggle(
        "edits",
        "Log Edits",
        "Whether to log edited messages",
        now.log_edits,
        |_| SETTINGS.change(|settings| settings.log_edits = !settings.log_edits),
    );
    page.toggle(
        "inline",
        "Inline Edits",
        "Whether to display edit history as part of message content",
        now.inline_edits,
        |app| {
            SETTINGS.change(|settings| settings.inline_edits = !settings.inline_edits);
            app.redraw_messages();
        },
    );
    page.toggle(
        "bots",
        "Ignore Bots",
        "Whether to ignore messages by bots",
        now.ignore_bots,
        |_| SETTINGS.change(|settings| settings.ignore_bots = !settings.ignore_bots),
    );
    page.toggle(
        "self",
        "Ignore Self",
        "Whether to ignore messages by yourself",
        now.ignore_self,
        |_| SETTINGS.change(|settings| settings.ignore_self = !settings.ignore_self),
    );
    page.field(
        "users",
        "Ignore Users",
        "Comma-separated list of user IDs to ignore",
        &now.ignore_users,
        |ids| SETTINGS.change(|settings| ids.clone_into(&mut settings.ignore_users)),
    );
    page.field(
        "channels",
        "Ignore Channels",
        "Comma-separated list of channel IDs to ignore",
        &now.ignore_channels,
        |ids| SETTINGS.change(|settings| ids.clone_into(&mut settings.ignore_channels)),
    );
    page.field(
        "guilds",
        "Ignore Guilds",
        "Comma-separated list of guild IDs to ignore",
        &now.ignore_guilds,
        |ids| SETTINGS.change(|settings| ids.clone_into(&mut settings.ignore_guilds)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, edited: bool) -> Value {
        let edited = edited.then_some("2026-12-25T00:00:00Z");
        json!({ "content": text, "edited_timestamp": edited })
    }

    fn contents(log: &Log) -> Vec<&str> {
        log.edits[&1]
            .iter()
            .map(|edit| edit.content.as_str())
            .collect()
    }

    #[test]
    fn a_moment_is_said_as_discord_does() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            seconds("2026-12-25T17:32:13.672000+00:00"),
            Some(1_798_219_933)
        );
        assert_eq!(seconds("2024-02-29T23:59:59Z"), Some(1_709_251_199));
        assert_eq!(seconds("soon"), None);
        // SAFETY: plain numbers.
        let mut here = unsafe { std::mem::zeroed::<libc::tm>() };
        (here.tm_year, here.tm_mon, here.tm_mday, here.tm_wday) = (126, 11, 25, 5);
        (here.tm_hour, here.tm_min) = (17, 5);
        let said = super::said(&here).unwrap();
        assert_eq!(said, "Friday, December 25, 2026 at 5:05 PM");
        here.tm_hour = 0;
        assert!(super::said(&here).unwrap().ends_with("at 12:05 AM"));
    }

    #[test]
    fn earlier_texts_are_kept_in_order_and_only_of_edits() {
        let mut log = Log::default();
        log.note(1, &said("a", false), true);
        log.note(1, &said("a", false), true);
        assert!(log.edits.is_empty());
        log.note(1, &said("b", true), true);
        log.note(1, &said("c", true), true);
        assert_eq!(contents(&log), ["a", "b"]);
        assert_eq!(log.seen[&1]["content"], "c");
        // Turned off, an edit is seen but not kept.
        log.note(1, &said("d", true), false);
        log.note(1, &said("e", true), true);
        assert_eq!(contents(&log), ["a", "b", "d"]);
        for number in 0..MOST_EDITS {
            log.note(1, &said(&number.to_string(), true), true);
        }
        assert_eq!(log.edits[&1].len(), MOST_EDITS);
    }

    #[test]
    fn the_oldest_messages_are_forgotten() {
        let mut log = Log::default();
        log.deleted.insert(0);
        for id in 0..=MOST as u64 {
            log.note(id, &said("a", false), true);
        }
        assert_eq!(log.seen.len(), MOST);
        assert!(!log.seen.contains_key(&0) && !log.deleted.contains(&0));
    }

    #[test]
    fn what_vencord_ignores_is_ignored() {
        let places = HashMap::from([("7".to_owned(), ["9".to_owned(), "8".to_owned()])]);
        let message = json!({ "author": { "id": "5", "bot": true }, "channel_id": "7" });
        let ignored = |set: fn(&mut Settings)| {
            let mut settings = Settings::default();
            set(&mut settings);
            super::ignored(&message, &settings, &places)
        };
        assert!(!ignored(|_| {}));
        assert!(ignored(|settings| settings.ignore_bots = true));
        assert!(ignored(|settings| settings.ignore_users = "4, 5".into()));
        assert!(ignored(|settings| settings.ignore_channels = "7".into()));
        assert!(ignored(|settings| settings.ignore_channels = "8".into()));
        assert!(ignored(|settings| settings.ignore_guilds = "9".into()));
        assert!(!ignored(|settings| settings.ignore_guilds = "7".into()));
        // Nothing is known of this one's channel.
        let settings = Settings {
            ignore_guilds: "9".into(),
            ..Settings::default()
        };
        assert!(!super::ignored(&json!({}), &settings, &places));
    }

    #[test]
    fn a_message_that_was_let_go_of_is_not_logged_again() {
        let mut log = Log::default();
        log.note(1, &said("a", false), true);
        log.deleted.insert(1);
        assert!(log.clear(1).is_some());
        // The menu that did it closes, which draws the message again.
        log.note(1, &said("a", false), true);
        assert!(!log.seen.contains_key(&1) && !highlighted(&log, 1));
        // One of which only edits were let go of is still there to log.
        log.note(2, &said("a", false), true);
        log.note(2, &said("b", true), true);
        assert!(log.clear(2).is_none() && !log.edits.contains_key(&2));
        log.note(2, &said("c", true), true);
        assert_eq!(log.edits[&2][0].content, "b");
    }

    #[test]
    fn a_channel_is_cleared_of_all_that_was_logged_in_it() {
        let mut log = Log::default();
        for (id, channel) in [(1, "7"), (2, "7"), (3, "8"), (4, "7")] {
            log.note(id, &json!({ "content": "a", "channel_id": channel }), true);
        }
        log.deleted.extend([1, 3]);
        let edit = Edit {
            content: "b".into(),
            at: String::new(),
        };
        log.edits.insert(1, vec![edit.clone()]);
        log.edits.insert(2, vec![edit]);
        let mut found = log.of_channel(7);
        found.sort_unstable();
        assert_eq!(found, [1, 2]);
        // A deleted message is let go of whole, an edited one stays.
        assert!(log.clear(1).is_some() && log.clear(2).is_none());
        assert!(log.of_channel(7).is_empty());
        assert!(!log.seen.contains_key(&1) && log.seen.contains_key(&2));
    }
}
