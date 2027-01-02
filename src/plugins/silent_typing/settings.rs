//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("silent-typing");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) enabled: bool,
    pub(super) show_icon: bool,
    pub(super) context_menu: bool,
    pub(super) is_enabled: bool,
    pub(super) show_typing_in: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            show_icon: false,
            context_menu: true,
            is_enabled: true,
            show_typing_in: String::new(),
        }
    }
}
