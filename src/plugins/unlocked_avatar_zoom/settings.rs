//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) const MIN_ZOOM: u8 = 2;
pub(super) const MAX_ZOOM: u8 = 16;
pub(super) const DEFAULT_ZOOM: u8 = 4;

pub(super) static SETTINGS: Kept<Settings> = Kept::new("unlocked-avatar-zoom");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) enabled: bool,
    pub(super) zoom_multiplier: u8,
}

impl Settings {
    pub(super) fn multiplier(&self) -> u8 {
        clamp_multiplier(self.zoom_multiplier)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            zoom_multiplier: DEFAULT_ZOOM,
        }
    }
}

pub(super) fn clamp_multiplier(value: u8) -> u8 {
    value.clamp(MIN_ZOOM, MAX_ZOOM)
}
