//! Learns from gateway events, and decides what is logged.
use super::settings::Settings;
use crate::api::flux;
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex, PoisonError,
        atomic::{AtomicU64, Ordering},
    },
};

/// The signed-in user's id.
pub(super) static SELF: AtomicU64 = AtomicU64::new(0);

/// The guild and the parent of each channel, as their ids.
pub(super) static PLACES: LazyLock<Mutex<HashMap<String, [String; 2]>>> =
    LazyLock::new(Mutex::default);

/// Remembers who is signed in and where channels are.
pub(super) fn learn(event: &flux::Event<'_>) {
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

/// Whether a message is not to be logged by what it is and where.
pub(super) fn ignored(
    message: &Value,
    settings: &Settings,
    places: &HashMap<String, [String; 2]>,
) -> bool {
    /// Any id in the text counts, however they are kept apart.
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

pub(super) fn logged(message: &Value, settings: &Settings) -> bool {
    let places = PLACES.lock().unwrap_or_else(PoisonError::into_inner);
    !ignored(message, settings, &places)
}
