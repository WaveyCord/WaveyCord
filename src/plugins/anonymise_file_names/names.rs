//! Makes up the names that files get.
use super::settings::{Method, Settings};
use serde_json::Value;
use std::{
    hash::{BuildHasher, Hasher, RandomState},
    time::{SystemTime, UNIX_EPOCH},
};

/// Renames the files at `list` in `body`, and says whether there were any.
pub(super) fn rename(body: &mut Value, list: &str, settings: &Settings) -> bool {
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
pub(super) fn anonymous(name: &str, settings: &Settings) -> String {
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
pub(super) fn extension(name: &str) -> &str {
    let Some(last) = name.rfind('.') else {
        return "";
    };
    let start = name[..last]
        .strip_suffix(".tar")
        .map_or(last, |stem| stem.len());
    &name[start..]
}

pub(super) fn random(length: usize) -> String {
    const LETTERS: &[u8; 62] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let letter = |_| {
        // Its keys come from the system's randomness.
        let number = RandomState::new().build_hasher().finish();
        char::from(LETTERS[(number % LETTERS.len() as u64) as usize])
    };
    (0..length).map(letter).collect()
}
