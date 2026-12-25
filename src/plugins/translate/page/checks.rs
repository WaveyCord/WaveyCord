//! Whether what was typed in works.
use crate::plugins::translate::service;
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// How checking a key went.
#[derive(Clone)]
pub(super) enum Check {
    Running,
    Works,
    Failed(String),
}

pub(super) static CHECKS: Mutex<Option<HashMap<String, Check>>> = Mutex::new(None);

pub(super) fn checks() -> MutexGuard<'static, Option<HashMap<String, Check>>> {
    CHECKS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Has `ask` tell, on a thread of its own, whether the credential `id` works.
pub(super) fn check(id: &str, ask: impl FnOnce() -> Result<(), String> + Send + 'static) {
    let note = |id: &str, check| {
        checks()
            .get_or_insert_default()
            .insert(id.to_owned(), check)
    };
    note(id, Check::Running);
    let id = id.to_owned();
    std::thread::spawn(move || {
        let end = match ask() {
            Ok(()) => Check::Works,
            Err(error) => Check::Failed(error),
        };
        checks().get_or_insert_default().insert(id, end);
    });
}

pub(super) fn unchecked(id: &str) {
    if let Some(checks) = checks().as_mut() {
        checks.remove(id);
    }
    service::note_credential(id, false);
}
