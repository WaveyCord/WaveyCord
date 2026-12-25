//! Which servers the user is in.
use super::NAME;
use crate::api::http::{self, Request};
use serde_json::Value;
use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

/// How long to wait before asking again after no answer.
const AGAIN: Duration = Duration::from_secs(30);

#[derive(Default)]
struct Known {
    servers: Vec<u64>,
    /// Whether that is still so.
    current: bool,
    asked: Option<Instant>,
}

static KNOWN: Mutex<Known> = Mutex::new(Known {
    servers: Vec::new(),
    current: false,
    asked: None,
});

fn lock() -> MutexGuard<'static, Known> {
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn known() -> Vec<u64> {
    lock().servers.clone()
}

/// The user joined or left one.
pub(super) fn changed() {
    lock().current = false;
}

/// Asks Discord for them, unless they are known or it was just asked.
pub(super) fn load() {
    let mut known = lock();
    if known.current || known.asked.is_some_and(|asked| asked.elapsed() < AGAIN) {
        return;
    }
    known.asked = Some(Instant::now());
    drop(known);
    let request = Request {
        method: "GET",
        path: "/users/@me/guilds".into(),
        body: None,
    };
    http::send(request, |answer| {
        let servers = answer.map(|answer| answer.json().and_then(|json| ids(&json)));
        match servers {
            Ok(Some(servers)) => {
                let mut known = lock();
                known.servers = servers;
                known.current = true;
            }
            Ok(None) => eprintln!("[waveycord] {NAME}: Discord did not list the servers."),
            Err(error) => eprintln!("[waveycord] {NAME}: {error}"),
        }
    });
}

pub(super) fn ids(servers: &Value) -> Option<Vec<u64>> {
    let id = |server: &Value| server["id"].as_str()?.parse().ok();
    servers.as_array()?.iter().map(id).collect()
}
