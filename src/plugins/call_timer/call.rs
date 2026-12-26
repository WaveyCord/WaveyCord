//! Which call the user is in, and since when.
use crate::api::{flux::Event, user};
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Call {
    /// Its channel, once the server told of it.
    pub(super) channel: Option<String>,
    /// When it started, and when it was last drawn, in milliseconds.
    pub(super) since: u64,
    pub(super) drawn: u64,
}

static CALL: Mutex<Option<Call>> = Mutex::new(None);

fn call() -> MutexGuard<'static, Option<Call>> {
    CALL.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

/// Takes from an event which channel the user is in.
pub(super) fn hear(event: &Event<'_>) {
    if event.name != "VOICE_STATE_UPDATE" {
        return;
    }
    let Some((data, own)) = event.json().zip(user::current()) else {
        return;
    };
    if data["user_id"].as_str().and_then(|id| id.parse().ok()) != Some(own) {
        return;
    }
    let mut call = call();
    *call = data["channel_id"]
        .as_str()
        .map(|channel| moved(call.take(), channel, now()));
}

/// The call after the user is in `channel`, which starts over in another one.
pub(super) fn moved(before: Option<Call>, channel: &str, now: u64) -> Call {
    /// Longer than between two drawings of a call that is going on.
    const GONE: u64 = 5000;
    let known = before.filter(|call| match &call.channel {
        Some(known) => known == channel,
        None => now.saturating_sub(call.drawn) < GONE,
    });
    let channel = Some(channel.to_owned());
    match known {
        Some(call) => Call { channel, ..call },
        None => Call {
            channel,
            since: now,
            drawn: now,
        },
    }
}

/// Since when the call that is being drawn is going.
pub(super) fn since() -> u64 {
    let now = now();
    let mut call = call();
    let call = call.get_or_insert(Call {
        channel: None,
        since: now,
        drawn: now,
    });
    call.drawn = now;
    call.since
}
