//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("platform-indicators");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) badges: bool,
    pub(in crate::plugins) messages: bool,
    pub(in crate::plugins) color_mobile_indicator: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            badges: true,
            messages: true,
            color_mobile_indicator: true,
        }
    }
}

pub(super) fn badges() -> bool {
    let settings = SETTINGS.get();
    settings.enabled && settings.badges
}

pub(super) fn colors_mobile() -> bool {
    let settings = SETTINGS.get();
    settings.enabled && settings.color_mobile_indicator
}

pub(super) fn shows() -> bool {
    let settings = SETTINGS.get();
    settings.enabled && settings.messages
}
