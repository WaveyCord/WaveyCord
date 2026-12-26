//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("call-timer");

pub(super) const FORMATS: [(&str, &str); 2] =
    [("stopwatch", "30d 23:00:42"), ("human", "30d 23h 00m 42s")];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) format: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            format: FORMATS[0].0.into(),
        }
    }
}
