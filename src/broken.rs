//! The plugins that do not work on the Discord that is running: those that are known not to,
//! by a list that is kept for each version, and those that turn out not to fit.
use crate::{
    engine::patch::Version,
    plugins::{PLUGINS, Plugin},
    storage, web,
};
use serde::{Deserialize, Serialize};
use std::{
    sync::{
        Mutex, OnceLock, PoisonError,
        mpsc::{Receiver, channel},
    },
    time::Duration,
};

const LISTS: &str = "https://raw.githubusercontent.com/WaveyCord/discord-versions/main";
/// Where the last list of each version is kept, for when there is no newer one.
const KEPT: &str = "broken-plugins";
/// How long Discord's start may wait for the list. It is asked for well before.
const PATIENCE: Duration = Duration::from_millis(1500);
/// The same if there is one from before, which is mostly the same.
const IMPATIENCE: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct List {
    broken: Vec<Entry>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    plugin: String,
    reason: String,
    /// Whether someone saw it not work. What only the test of a version tells is looked at
    /// here anyway, by a WaveyCord that may be newer than the tested one.
    reported: bool,
}

static ASKED: Mutex<Option<Receiver<Option<List>>>> = Mutex::new(None);
static HELD: OnceLock<Vec<Entry>> = OnceLock::new();
/// The names of what does not fit.
static UNFIT: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

fn place() -> Option<String> {
    let platform = if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    Some(format!("{platform}/{arch}/{}", Version::running()?))
}

fn file() -> Option<String> {
    Some(format!("{}.json", Version::running()?))
}

/// Asks for the list. Nothing but which version of Discord this is goes along.
pub(crate) fn ask() {
    let Some((place, file)) = place().zip(file()) else {
        return;
    };
    let (tell, told) = channel();
    *ASKED.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
    std::thread::spawn(move || tell.send(fetch(&place, &file)));
}

/// Has the list be there for when this version starts, which it does not do now.
pub(crate) fn prepare() {
    /// Far less than preparing may take.
    const LONGEST: Duration = Duration::from_secs(5);
    ask();
    let asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(told) = asked {
        let _ = told.recv_timeout(LONGEST);
    }
}

fn fetch(place: &str, file: &str) -> Option<List> {
    let answer = web::get(&format!("{LISTS}/{place}/broken-plugins.json"), &[]);
    let list = match answer {
        Ok(answer) if answer.status == 200 => serde_json::from_str::<List>(&answer.body).ok(),
        // Nobody tested this version yet.
        Ok(answer) if answer.status == 404 => Some(List::default()),
        _ => None,
    };
    if let Some(text) = list
        .as_ref()
        .and_then(|list| serde_json::to_string(list).ok())
    {
        let _ = storage::save(KEPT, file, &text);
    }
    list
}

/// Those that are known not to work, which stay off. There are none unless it was asked.
fn held() -> &'static [Entry] {
    HELD.get_or_init(|| {
        let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(told) = asked.take() else {
            return Vec::new();
        };
        let kept = file().and_then(|file| storage::read(KEPT, &file).ok());
        let kept = kept.and_then(|kept| serde_json::from_str::<List>(&kept).ok());
        let patience = if kept.is_some() { IMPATIENCE } else { PATIENCE };
        let list = told.recv_timeout(patience).ok().flatten().or(kept);
        let entries = list.unwrap_or_default().broken;
        entries.into_iter().filter(|entry| entry.reported).collect()
    })
}

/// Why `plugin` stays off, if it does.
pub(crate) fn why_off(plugin: &Plugin) -> Option<&'static str> {
    if plugin.required {
        return None;
    }
    let entry = held().iter().find(|entry| entry.plugin == plugin.name)?;
    Some(&entry.reason)
}

/// Notes that the patch `name` does not fit.
pub(crate) fn unfit(name: &'static str) {
    UNFIT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(name);
}

/// The names of the plugins that are on and do not work, all or in part, and whether none of
/// them does anything.
pub(crate) fn plugins() -> (Vec<&'static str>, bool) {
    let unfit = UNFIT.lock().unwrap_or_else(PoisonError::into_inner);
    let on = |plugin: &&Plugin| plugin.controls.is_none_or(|controls| (controls.enabled)());
    let written = PLUGINS.iter().filter(|plugin| plugin.start.is_some());
    let broken = written
        .filter(|plugin| {
            why_off(plugin).is_some() || plugin.all().any(|patch| unfit.contains(&patch.name()))
        })
        .filter(on)
        .collect::<Vec<_>>();
    let all_off = broken.iter().all(|plugin| why_off(plugin).is_some());
    (broken.iter().map(|plugin| plugin.name).collect(), all_off)
}

/// Where there is more to read about this version.
pub(crate) fn page() -> Option<String> {
    let place = place()?;
    let (platform, version) = place.rsplit_once('/')?;
    let platform = platform.replace('/', "-");
    Some(format!(
        "https://github.com/WaveyCord/discord-versions/blob/main/{platform}/{version}.md"
    ))
}

/// What to say about `plugins`, of which some may still do a part of what they are for.
pub(crate) fn sentence(plugins: &[&str], all_off: bool) -> Option<String> {
    let (names, one) = match plugins {
        [] => return None,
        [one] => ((*one).to_owned(), true),
        [first, second] => (format!("{first} and {second}"), false),
        [first, second, third] => (format!("{first}, {second} and {third}"), false),
        many => (format!("{} WaveyCord plugins", many.len()), false),
    };
    let (are, them, does) = if one {
        ("is", "it", "doesn't")
    } else {
        ("are", "them", "don't")
    };
    if all_off {
        return Some(format!(
            "{names} {are} broken on this version of Discord, so WaveyCord turned {them} off."
        ));
    }
    Some(format!(
        "{names} {does} fully work on this version of Discord yet."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_off_before_anyone_asked() {
        assert!(PLUGINS.iter().all(|plugin| why_off(plugin).is_none()));
    }

    #[test]
    fn plugins_are_named_unless_there_are_many() {
        assert_eq!(sentence(&[], true), None);
        let says = |plugins: &[&str], all_off| sentence(plugins, all_off).unwrap();
        assert!(says(&["DevTools"], true).starts_with("DevTools is broken"));
        assert!(says(&["DevTools"], false).starts_with("DevTools doesn't fully"));
        assert!(says(&["A", "B", "C"], true).starts_with("A, B and C are broken"));
        assert!(says(&["A", "B", "C", "D"], false).starts_with("4 WaveyCord plugins don't"));
    }

    #[test]
    fn a_published_list_is_read() {
        let list = r#"{"platform": "linux", "broken": [
            {"plugin": "Translate", "reason": "crashes", "reported": true},
            {"plugin": "DevTools", "reason": "not found"}]}"#;
        let list = serde_json::from_str::<List>(list).unwrap();
        let reported = list.broken.iter().map(|entry| entry.reported);
        assert_eq!(reported.collect::<Vec<_>>(), [true, false]);
    }
}
