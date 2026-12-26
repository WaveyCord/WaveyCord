//! Who is online from where, read off gateway events.
use super::NAME;
use crate::api::{flux::Event, messages, user};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

/// The status someone has on each platform they are online from.
pub(super) type Platforms = BTreeMap<String, String>;

#[derive(Default)]
pub(super) struct Known {
    pub(in crate::plugins) platforms: HashMap<u64, Platforms>,
    /// The user's own, by their sessions.
    pub(in crate::plugins) own: Platforms,
    /// The id of this client's own session.
    pub(in crate::plugins) session: Option<String>,
}

impl Known {
    /// Whether someone is on a phone, with any status, and not online elsewhere. Discord
    /// never draws this client's own status as a phone.
    pub(super) fn on_phone(&self, person: u64) -> bool {
        self.phone(person, user::current())
    }

    /// What is known of `person`.
    pub(super) fn of(&self, person: u64) -> Option<&Platforms> {
        if user::current() == Some(person) {
            return Some(&self.own).filter(|own| !own.is_empty());
        }
        self.platforms.get(&person)
    }

    pub(super) fn phone(&self, person: u64, own: Option<u64>) -> bool {
        let online = |platforms: &Platforms, platform| {
            platforms
                .get(platform)
                .is_some_and(|status| status == "online")
        };
        own != Some(person)
            && self.platforms.get(&person).is_some_and(|platforms| {
                platforms.contains_key("mobile")
                    && !online(platforms, "desktop")
                    && !online(platforms, "vr")
            })
    }
}

pub(super) static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

pub(super) fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Takes from an event who is online from where.
pub(super) fn hear(event: &Event<'_>) {
    let own = matches!(event.name, "READY" | "SESSIONS_REPLACE");
    let others = matches!(
        event.name,
        "READY"
            | "READY_SUPPLEMENTAL"
            | "PRESENCE_UPDATE"
            | "GUILD_MEMBERS_CHUNK"
            | "GUILD_MEMBER_LIST_UPDATE"
            | "THREAD_MEMBERS_UPDATE"
            | "THREAD_MEMBER_LIST_UPDATE"
    );
    if !own && !others {
        return;
    }
    let Some(data) = event.json() else {
        return;
    };
    let mut found = Vec::new();
    if others {
        presences(&data, &mut found);
    }
    let mut changed = Vec::new();
    let mut known = known();
    if event.name == "READY" {
        known.session = data["session_id"].as_str().map(str::to_owned);
    }
    if own {
        let list = if data.is_array() {
            &data
        } else {
            &data["sessions"]
        };
        let own = sessions(list, known.session.as_deref());
        if known.own != own {
            known.own = own;
            changed.extend(user::current());
        }
    }
    // Once each, so the terminal tells how far this gets.
    static HEARD: AtomicBool = AtomicBool::new(false);
    if !found.is_empty() && !HEARD.swap(true, Ordering::Relaxed) {
        let (count, name) = (found.len(), event.name);
        eprintln!("[waveycord] {NAME}: {name} told of {count} statuses.");
    }
    for (user, platforms) in found {
        let before = known.platforms.get(&user);
        if before.map_or(platforms.is_empty(), |before| *before == platforms) {
            continue;
        }
        if platforms.is_empty() {
            known.platforms.remove(&user);
        } else {
            known.platforms.insert(user, platforms);
        }
        changed.push(user);
    }
    drop(known);
    if !changed.is_empty() {
        messages::changed_by(changed);
    }
}

pub(super) fn id(value: &Value) -> Option<u64> {
    value.as_str()?.parse().ok()
}

/// Every presence in `data`, wherever the event has them.
pub(super) fn presences(data: &Value, found: &mut Vec<(u64, Platforms)>) {
    match data {
        Value::Array(items) => items.iter().for_each(|item| presences(item, found)),
        Value::Object(fields) => {
            let user = id(&data["user"]["id"]).or_else(|| id(&data["user_id"]));
            if let (Some(user), Some(status)) = (user, data["client_status"].as_object()) {
                let status = status.iter().filter_map(|(platform, status)| {
                    Some((platform.clone(), status.as_str()?.to_owned()))
                });
                found.push((user, status.collect()));
            }
            fields.values().for_each(|field| presences(field, found));
        }
        _ => {}
    }
}

/// The user's own platforms: of two sessions on one, the more present counts. This one is
/// `this`, which is on a desktop whatever Discord makes of it, also while invisible.
pub(super) fn sessions(list: &Value, this: Option<&str>) -> Platforms {
    const DESKTOP: &str = "desktop";
    let presence = |status: &str| match status {
        "online" => 2,
        "idle" => 1,
        _ => 0,
    };
    let mut list = list
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|session| {
            let own = this.is_some() && session["session_id"].as_str() == this;
            let client = session["client_info"]["client"].as_str();
            let client = if own { DESKTOP } else { client? };
            let status = session["status"].as_str()?;
            (client != "unknown").then(|| (client.to_owned(), status.to_owned()))
        })
        .collect::<Vec<_>>();
    list.sort_by_key(|(_, status)| presence(status));
    let mut platforms = list.into_iter().collect::<Platforms>();
    if this.is_some() {
        let invisible = || "invisible".to_owned();
        platforms.entry(DESKTOP.into()).or_insert_with(invisible);
    }
    platforms
}
