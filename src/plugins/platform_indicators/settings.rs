//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("platform-indicators");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) messages: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            messages: true,
        }
    }
}

pub(super) fn shows() -> bool {
    let settings = SETTINGS.get();
    settings.enabled && settings.messages
}
