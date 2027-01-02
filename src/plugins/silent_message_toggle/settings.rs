//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("silent-message-toggle");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) enabled: bool,
    pub(super) persist_state: bool,
    pub(super) auto_disable: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            persist_state: false,
            auto_disable: true,
        }
    }
}
