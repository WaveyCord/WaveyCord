//! A native take on Vencord's PlatformIndicators (GPL-3.0-or-later).
//!
//! The client keeps where someone is online from in stores of its own. The same is in
//! the gateway events that fill those, so it is read off them.
use super::{Controls, Plugin};
use crate::{
    api::{
        decorations::{self, Sign},
        flux::{self, Action, Event},
        messages,
    },
    storage::Kept,
    ui::kit::{self, Page},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

const NAME: &str = "PlatformIndicators";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Adds platform indicators (Desktop, Mobile, Web...) to users",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: decorations::ready,
        enabled: || SETTINGS.get().enabled,
        switch: || {
            SETTINGS.change(|settings| settings.enabled = !settings.enabled);
            decorations::everywhere(shows());
        },
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

static SETTINGS: Kept<Settings> = Kept::new("platform-indicators");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    messages: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            messages: true,
        }
    }
}

/// The status someone has on each platform they are online from.
type Platforms = BTreeMap<String, String>;

#[derive(Default)]
struct Known {
    platforms: HashMap<u64, Platforms>,
    own: Option<u64>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn start() -> Result<(), String> {
    crate::api::install()?;
    flux::intercept(|event| {
        hear(event);
        Action::Pass
    });
    decorations::add(|message| {
        let author = &message.json["author"];
        if !shows() || author["bot"] == true {
            return Vec::new();
        }
        let known = known();
        let platforms = id(&author["id"]).and_then(|id| known.platforms.get(&id));
        platforms.map(signs).unwrap_or_default()
    });
    decorations::everywhere(shows());
    Ok(())
}

fn shows() -> bool {
    let settings = SETTINGS.get();
    settings.enabled && settings.messages
}

/// Vencord's icons, in the sizes that it has them in and the color of each status.
fn signs(platforms: &Platforms) -> Vec<Sign> {
    let sign = |(platform, status): (&String, &String)| {
        let (icon, size) = match platform.as_str() {
            "web" => ("GlobeEarth", 20.0),
            "mobile" => ("MobilePhone", 17.0),
            "embedded" => ("GameController", 20.0),
            "vr" => ("VrHeadset", 20.0),
            _ => ("Screen", 20.0),
        };
        let color = match status.as_str() {
            "online" => "icon-status-online",
            "idle" => "icon-status-idle",
            "dnd" => "icon-status-dnd",
            _ => "icon-status-offline",
        };
        Sign { icon, size, color }
    };
    platforms.iter().map(sign).collect()
}

/// Takes from an event who is online from where.
fn hear(event: &Event<'_>) {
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
    let mut known = known();
    if event.name == "READY" {
        known.own = id(&data["user"]["id"]);
    }
    if own && let Some(user) = known.own {
        let list = if data.is_array() {
            &data
        } else {
            &data["sessions"]
        };
        found.push((user, sessions(list)));
    }
    // Once each, so the terminal tells how far this gets.
    static HEARD: AtomicBool = AtomicBool::new(false);
    if !found.is_empty() && !HEARD.swap(true, Ordering::Relaxed) {
        let (count, name) = (found.len(), event.name);
        eprintln!("[waveycord] {NAME}: {name} told of {count} statuses.");
    }
    let mut changed = Vec::new();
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

fn id(value: &Value) -> Option<u64> {
    value.as_str()?.parse().ok()
}

/// Every presence in `data`, wherever the event has them.
fn presences(data: &Value, found: &mut Vec<(u64, Platforms)>) {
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

/// The user's own platforms: of two sessions on one, the more present counts.
fn sessions(list: &Value) -> Platforms {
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
            let client = session["client_info"]["client"].as_str()?;
            let status = session["status"].as_str()?;
            (client != "unknown").then(|| (client.to_owned(), status.to_owned()))
        })
        .collect::<Vec<_>>();
    list.sort_by_key(|(_, status)| presence(status));
    list.into_iter().collect()
}

fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "messages",
        "Messages",
        "Show indicators inside messages",
        now.messages,
        |app| {
            SETTINGS.change(|settings| settings.messages = !settings.messages);
            decorations::everywhere(shows());
            app.redraw_messages();
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn presences_are_found_wherever_an_event_has_them() {
        let mut found = Vec::new();
        presences(
            &json!({ "ops": [{ "items": [{ "member": {
                "user": { "id": "7" },
                "presence": { "user": { "id": "7" }, "client_status": { "web": "idle" } },
            } }] }], "friends": [{ "user_id": "8", "client_status": {} }] }),
            &mut found,
        );
        found.sort();
        let web = Platforms::from([("web".into(), "idle".into())]);
        assert_eq!(found, [(7, web), (8, Platforms::new())]);
    }

    #[test]
    fn the_more_present_of_two_sessions_counts() {
        let session = |client: &str, status: &str| json!({ "status": status, "client_info": { "client": client } });
        let list = json!([
            session("desktop", "online"),
            session("desktop", "dnd"),
            session("mobile", "idle"),
            session("unknown", "online"),
        ]);
        let platforms = sessions(&list);
        assert_eq!(platforms["desktop"], "online");
        assert_eq!(platforms["mobile"], "idle");
        assert_eq!(platforms.len(), 2);
    }
}
