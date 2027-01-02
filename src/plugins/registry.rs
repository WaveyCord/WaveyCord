//! Central runtime readiness registry for plugins.
//!
//! Replaces per-plugin `static READY: AtomicBool` globals with a single table populated
//! by `runtime::boot` once a plugin finishes starting.
use std::{
    collections::HashSet,
    sync::{PoisonError, RwLock},
};

static READY: RwLock<Option<HashSet<&'static str>>> = RwLock::new(None);

/// Marks `name` as ready after its `start` callback succeeds.
pub(crate) fn mark_ready(name: &'static str) {
    let mut guard = READY.write().unwrap_or_else(PoisonError::into_inner);
    guard.get_or_insert_with(HashSet::new).insert(name);
}

/// Returns whether `name` completed startup cleanly.
pub fn is_ready(name: &str) -> bool {
    let guard = READY.read().unwrap_or_else(PoisonError::into_inner);
    guard.as_ref().is_some_and(|set| set.contains(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_ready_plugins_by_name() {
        const PROBE: &str = "__test_registry_probe__";
        assert!(!is_ready(PROBE));
        mark_ready(PROBE);
        assert!(is_ready(PROBE));
    }
}
