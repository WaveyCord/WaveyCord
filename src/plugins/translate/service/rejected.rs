//! Remembers what did not work.
use std::{
    collections::HashSet,
    sync::{Mutex, PoisonError},
};

/// The credentials that were last turned down.
pub(super) static REJECTED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Notes whether the credential `id` was turned down.
pub fn note_credential(id: &str, rejected: bool) {
    let mut known = REJECTED.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    if rejected {
        known.insert(id.to_owned());
    } else {
        known.remove(id);
    }
}

pub fn rejected(id: &str) -> bool {
    let known = REJECTED.lock().unwrap_or_else(PoisonError::into_inner);
    known.as_ref().is_some_and(|known| known.contains(id))
}
