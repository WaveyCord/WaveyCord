use super::{
    log::{Edit, Log, MOST, MOST_EDITS},
    look::highlighted,
    settings::Settings,
    time::seconds,
};
use serde_json::{Value, json};
use std::collections::HashMap;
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
    let said = super::time::said(&here).unwrap();
    assert_eq!(said, "Friday, December 25, 2026 at 5:05 PM");
    here.tm_hour = 0;
    assert!(super::time::said(&here).unwrap().ends_with("at 12:05 AM"));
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
fn what_is_to_be_ignored_is_ignored() {
    let places = HashMap::from([("7".to_owned(), ["9".to_owned(), "8".to_owned()])]);
    let message = json!({ "author": { "id": "5", "bot": true }, "channel_id": "7" });
    let ignored = |set: fn(&mut Settings)| {
        let mut settings = Settings::default();
        set(&mut settings);
        super::events::ignored(&message, &settings, &places)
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
    assert!(!super::events::ignored(&json!({}), &settings, &places));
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

#[test]
fn the_history_has_each_text_with_when_it_was_first_said() {
    let said = |text: &str, edited: Option<&str>| json!({ "content": text, "timestamp": "sent", "edited_timestamp": edited });
    let states = |log: &Log| {
        let states = log.history(1).unwrap().into_iter();
        states
            .map(|state| format!("{} {}", state.at, state.content))
            .collect::<Vec<_>>()
    };
    let mut log = Log::default();
    assert!(log.history(1).is_none());
    log.note(1, &said("a", None), true);
    assert_eq!(states(&log), ["sent a"]);
    log.note(1, &said("b", Some("first")), true);
    log.note(1, &said("c", Some("second")), true);
    assert_eq!(states(&log), ["sent a", "first b", "second c"]);
    // One that was edited before it was seen starts there.
    let mut late = Log::default();
    late.note(1, &said("b", Some("first")), true);
    late.note(1, &said("c", Some("second")), true);
    assert_eq!(states(&late), ["first b", "second c"]);
    // When the oldest text is let go of, the next one keeps its own time.
    for number in 0..MOST_EDITS {
        log.note(
            1,
            &said(&number.to_string(), Some(&format!("at {number}"))),
            true,
        );
    }
    assert_eq!(states(&log)[0], "second c");
    assert_eq!(states(&log).len(), MOST_EDITS + 1);
}

#[test]
fn a_moment_is_told_by_how_near_it_is() {
    // SAFETY: plain numbers.
    let mut then = unsafe { std::mem::zeroed::<libc::tm>() };
    (then.tm_year, then.tm_mon, then.tm_mday, then.tm_yday) = (126, 0, 1, 0);
    (then.tm_hour, then.tm_min) = (17, 5);
    let (mut next, mut later) = (then, then);
    next.tm_yday = 1;
    later.tm_yday = 2;
    let near = super::time::near;
    assert_eq!(near(&then, &then, &later), "Today at 5:05 PM");
    assert_eq!(near(&then, &next, &then), "Yesterday at 5:05 PM");
    assert_eq!(near(&then, &later, &next), "01/01/2026 5:05 PM");
}
