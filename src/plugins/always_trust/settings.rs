//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("always-trust");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) domain: bool,
    pub(in crate::plugins) file: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            domain: true,
            file: true,
        }
    }
}
