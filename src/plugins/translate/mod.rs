//! A native take on Vencord's Translate (GPL-3.0-or-later), with the AI models, the
//! Mixed mode and the progress of <https://github.com/Equicord/Equicord/pull/1453>:
//! translates messages below them, and the user's own as they are sent.
mod ai;
mod languages;
mod page;
mod service;
mod settings;

use super::{Controls, Plugin, outgoing};
use crate::{
    api::{
        self, App, composer,
        http::{self, Action, Outgoing},
        menus::{self, Item, Menu, Target},
        messages::{self, Accessory, Button, Link, Look, Message, Place},
    },
    ui::{self, kit},
};
use service::Translation;
use settings::{change, settings};
use std::{
    collections::HashMap,
    sync::{
        LazyLock, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

const NAME: &str = "Translate";
/// Mana's icon of two scripts.
const ICON: &str = "Language";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Translate messages with Google Translate, DeepL, Kagi, AI or a mix of providers.",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || settings().enabled,
        switch: || change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(page::draw),
};

static READY: AtomicBool = AtomicBool::new(false);

/// What is below a message.
enum Shown {
    /// How far along its translation is.
    Progress(String),
    Done(Translation),
    Failed(String),
}

static SHOWN: LazyLock<Mutex<HashMap<u64, Shown>>> = LazyLock::new(Mutex::default);

/// How far along the translations of messages being sent are, by a number each.
static SENDING: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

fn sending() -> MutexGuard<'static, Vec<(u64, String)>> {
    SENDING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Translates a message being sent, telling the chat bar how far along it is.
fn translate_sent(text: &str) -> Result<Translation, String> {
    /// Takes its line out however the translation ends.
    struct Line(u64);
    impl Drop for Line {
        fn drop(&mut self) {
            sending().retain(|(number, _)| *number != self.0);
        }
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let line = Line(NEXT.fetch_add(1, Ordering::Relaxed));
    sending().push((line.0, "Translating…".into()));
    service::translate(false, text, &|status| {
        for (number, known) in sending().iter_mut() {
            if *number == line.0 {
                status.clone_into(known);
            }
        }
    })
}

fn shown() -> MutexGuard<'static, HashMap<u64, Shown>> {
    SHOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn start() -> Result<(), String> {
    api::install()?;
    messages::add_button(Button {
        id: "waveycord-translate",
        look: |message| {
            (settings().enabled && content(message).is_some()).then_some(Look {
                icon: ICON,
                label: "Translate",
            })
        },
        click: |message, app| begin(message, app),
    });
    menus::patch(Menu::Message, |target| {
        let there = messages::get(target.id).is_some_and(|message| content(&message).is_some());
        let item = (settings().enabled && there).then_some(Item {
            id: "waveycord-translate",
            label: "Translate",
            icon: Some(ICON),
            danger: false,
            click: |target: Target, app| {
                if let Some(message) = messages::get(target.id) {
                    begin(&message, app);
                }
            },
        });
        item.into_iter().collect()
    });
    messages::add_accessory(note);
    composer::add_button(composer::Button {
        id: "waveycord-translate-bar",
        look: || {
            let settings = settings();
            settings.enabled.then(|| composer::Look {
                icon: ICON,
                label: "Translate your messages before sending",
                on: settings.automatic,
                status: sending().last().map(|(_, status)| ui::keep(status)),
            })
        },
        click: |_| change(|settings| settings.automatic = !settings.automatic),
    });
    http::intercept(outgoing);
    READY.store(true, Ordering::Release);
    Ok(())
}

/// What `message` says: its own text, that of the message it forwards, or what
/// AutoMod stopped.
fn content(message: &Message) -> Option<&str> {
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
fn begin(message: &Message, app: &App) {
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

fn note(message: &Message) -> Option<Accessory> {
    if !settings().enabled {
        return None;
    }
    let shown = shown();
    let state = shown.get(&message.id)?;
    // Laid out and worded as in Vencord, which has no progress or failures here.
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

fn dismiss(id: u64, app: &App) {
    shown().remove(&id);
    app.redraw_message(id);
}

/// Has a message of the user's wait for its translation before it leaves.
fn outgoing(request: &Outgoing<'_>) -> Action {
    if request.method != "POST" || !request.path().is_some_and(outgoing::sends) {
        return Action::Pass;
    }
    let on = {
        let settings = settings();
        settings.enabled && settings.automatic
    };
    if !on {
        return Action::Pass;
    }
    let Ok(mut body) = serde_json::from_slice::<serde_json::Value>(request.body) else {
        return Action::Pass;
    };
    let Some(text) = body["content"].as_str().map(str::to_owned) else {
        return Action::Pass;
    };
    if text.trim().is_empty() {
        return Action::Pass;
    }
    Action::Wait(Box::new(move || {
        match translate_sent(&text) {
            Ok(translation) => {
                body["content"] = translation.text.into();
                Action::Change {
                    path: None,
                    body: Some(body.to_string().into_bytes()),
                }
            }
            // It leaves as it was written, as it does in Vencord.
            Err(error) => {
                eprintln!("[waveycord] A message was sent untranslated: {error}");
                Action::Pass
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn said(json: serde_json::Value) -> Option<String> {
        content(&Message { id: 7, json }).map(str::to_owned)
    }

    #[test]
    fn what_a_message_says_is_found() {
        assert_eq!(said(json!({ "content": "Hi" })).unwrap(), "Hi");
        let forwarded = json!({
            "content": "", "message_snapshots": [{ "message": { "content": "Forwarded" } }],
        });
        assert_eq!(said(forwarded).unwrap(), "Forwarded");
        let stopped = json!({
            "content": "",
            "embeds": [{ "type": "rich", "description": "no" },
                { "type": "auto_moderation_message", "description": "Stopped" }],
        });
        assert_eq!(said(stopped).unwrap(), "Stopped");
        assert_eq!(said(json!({ "content": " ", "embeds": [] })), None);
    }
}
