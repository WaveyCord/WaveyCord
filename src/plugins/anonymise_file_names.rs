//! A native take on Vencord's AnonymiseFileNames (GPL-3.0-or-later).
use super::{Controls, Plugin, outgoing};
use crate::{
    api::http::{self, Action, Outgoing},
    storage::Kept,
    ui::kit::{self, Page},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const NAME: &str = "AnonymiseFileNames";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Anonymise uploaded file names",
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

static READY: AtomicBool = AtomicBool::new(false);
static SETTINGS: Kept<Settings> = Kept::new("anonymise-file-names");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Method {
    Random,
    Consistent,
    Timestamp,
}

const METHODS: [(&str, &str, Method); 3] = [
    ("random", "Random Characters", Method::Random),
    ("consistent", "Consistent", Method::Consistent),
    ("timestamp", "Timestamp", Method::Timestamp),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    method: Method,
    /// How many random characters.
    length: usize,
    consistent: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            method: Method::Random,
            length: 7,
            consistent: "image".into(),
        }
    }
}

fn start() -> Result<(), String> {
    crate::api::install()?;
    http::intercept(outgoing);
    READY.store(true, Ordering::Release);
    Ok(())
}

fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    let chosen = METHODS.iter().find(|(.., method)| *method == now.method);
    page.select(
        "method",
        "Anonymising method",
        "",
        &METHODS.map(|(id, label, _)| (id, label)),
        chosen.map_or("", |(id, ..)| id),
        |id, _| {
            if let Some((.., method)) = METHODS.iter().find(|(known, ..)| *known == id) {
                SETTINGS.change(|settings| settings.method = *method);
            }
        },
    );
    match now.method {
        Method::Random => {
            let length = now.length.to_string();
            page.field(
                "length",
                "Random characters length",
                "1 to 64.",
                &length,
                |text| {
                    if let Some(length) =
                        text.parse().ok().filter(|length| (1..=64).contains(length))
                    {
                        SETTINGS.change(|settings| settings.length = length);
                    }
                },
            );
        }
        Method::Consistent => {
            page.field(
                "consistent",
                "Consistent filename",
                "",
                &now.consistent,
                |text| {
                    if !text.is_empty() {
                        SETTINGS.change(|settings| settings.consistent = text.to_owned());
                    }
                },
            );
        }
        Method::Timestamp => {}
    }
}

fn outgoing(request: &Outgoing<'_>) -> Action {
    let settings = SETTINGS.get().clone();
    if !settings.enabled || request.method != "POST" {
        return Action::Pass;
    }
    // Files are announced, uploaded elsewhere, then named again by the message, which
    // is all of a post in a forum but for its title.
    let parts = request.path().and_then(outgoing::parts).unwrap_or_default();
    let list = match parts[..] {
        ["attachments"] => "/files",
        ["messages"] => "/attachments",
        ["threads"] => "/message/attachments",
        _ => return Action::Pass,
    };
    let Ok(mut body) = serde_json::from_slice::<Value>(request.body) else {
        return Action::Pass;
    };
    if !rename(&mut body, list, &settings) {
        return Action::Pass;
    }
    Action::Change {
        path: None,
        body: Some(body.to_string().into_bytes()),
    }
}

/// Renames the files at `list` in `body`, and says whether there were any.
fn rename(body: &mut Value, list: &str, settings: &Settings) -> bool {
    /// What Discord calls every voice message.
    const VOICE: &str = "voice-message.ogg";
    let files = body.pointer_mut(list).and_then(Value::as_array_mut);
    let mut renamed = false;
    for file in files.into_iter().flatten() {
        if let Some(name) = file["filename"].as_str().filter(|name| *name != VOICE) {
            file["filename"] = anonymous(name, settings).into();
            renamed = true;
        }
    }
    renamed
}

/// Another name for the file `name`, still of its kind, and a spoiler if it was.
fn anonymous(name: &str, settings: &Settings) -> String {
    const SPOILER: &str = "SPOILER_";
    let (spoiler, name) = match name.strip_prefix(SPOILER) {
        Some(name) => (SPOILER, name),
        None => ("", name),
    };
    let stem = match settings.method {
        Method::Random => random(settings.length),
        Method::Consistent => settings.consistent.clone(),
        Method::Timestamp => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_millis())
            .to_string(),
    };
    format!("{spoiler}{stem}{}", extension(name))
}

/// The end of `name` that says its kind, like `.png` or `.tar.gz`.
fn extension(name: &str) -> &str {
    let Some(last) = name.rfind('.') else {
        return "";
    };
    let start = name[..last]
        .strip_suffix(".tar")
        .map_or(last, |stem| stem.len());
    &name[start..]
}

fn random(length: usize) -> String {
    const LETTERS: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let letter = |_| {
        // Its keys come from the system's randomness.
        let number = RandomState::new().build_hasher().finish();
        char::from(LETTERS[(number % LETTERS.len() as u64) as usize])
    };
    (0..length).map(letter).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn named(method: Method) -> Settings {
        Settings {
            method,
            ..Settings::default()
        }
    }

    #[test]
    fn names_go_and_kinds_stay() {
        let same = named(Method::Consistent);
        for (before, after) in [
            ("My Holiday.png", "image.png"),
            ("SPOILER_My Holiday.png", "SPOILER_image.png"),
            ("backup.of.me.tar.gz", "image.tar.gz"),
            ("secret", "image"),
        ] {
            assert_eq!(anonymous(before, &same), after);
        }
        let random = anonymous("me.png", &named(Method::Random));
        assert_eq!(random.len(), 7 + ".png".len());
        assert_ne!(random, anonymous("me.png", &named(Method::Random)));
    }

    #[test]
    fn only_new_files_are_renamed() {
        let same = named(Method::Consistent);
        let mut body = json!({ "content": "me.png", "attachments": [
            { "id": "0", "filename": "me.png", "uploaded_filename": "a/me.png" },
            { "id": "1", "filename": "voice-message.ogg" },
            { "id": "5" },
        ]});
        assert!(rename(&mut body, "/attachments", &same));
        assert_eq!(
            body,
            json!({ "content": "me.png", "attachments": [
                { "id": "0", "filename": "image.png", "uploaded_filename": "a/me.png" },
                { "id": "1", "filename": "voice-message.ogg" },
                { "id": "5" },
            ]})
        );
        assert!(!rename(
            &mut json!({ "content": "Hi" }),
            "/attachments",
            &same
        ));
    }
}
