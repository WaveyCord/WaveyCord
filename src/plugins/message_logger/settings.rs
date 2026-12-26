//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

/// The values of the delete style and what they are called.
pub(super) const STYLES: [(&str, &str); 2] = [("text", "Red text"), ("overlay", "Red overlay")];

pub(super) static SETTINGS: Kept<Settings> = Kept::new("message-logger");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) delete_style: String,
    pub(in crate::plugins) log_deletes: bool,
    pub(in crate::plugins) collapse_deleted: bool,
    pub(in crate::plugins) log_edits: bool,
    pub(in crate::plugins) inline_edits: bool,
    pub(in crate::plugins) ignore_bots: bool,
    pub(in crate::plugins) ignore_self: bool,
    pub(in crate::plugins) ignore_users: String,
    pub(in crate::plugins) ignore_channels: String,
    pub(in crate::plugins) ignore_guilds: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            delete_style: STYLES[0].0.into(),
            log_deletes: true,
            collapse_deleted: false,
            log_edits: true,
            inline_edits: true,
            ignore_bots: false,
            ignore_self: false,
            ignore_users: String::new(),
            ignore_channels: String::new(),
            ignore_guilds: String::new(),
        }
    }
}
