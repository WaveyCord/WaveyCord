//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("no-blocked-messages");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) enabled: bool,
    pub(super) ignore_messages: bool,
    pub(super) apply_to_ignored_users: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            ignore_messages: false,
            apply_to_ignored_users: true,
        }
    }
}
