//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("review-db");

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub enabled: bool,
    /// Notify about new reviews on startup.
    pub notify_reviews: bool,
    /// Display warning to be respectful at the top of the reviews list.
    pub show_warning: bool,
    /// Hide timestamps on reviews.
    pub hide_timestamps: bool,
    /// Hide reviews from blocked users.
    pub hide_blocked_users: bool,
    /// The newest review that was told of.
    pub last_review_id: Option<u64>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            notify_reviews: true,
            show_warning: true,
            hide_timestamps: false,
            hide_blocked_users: true,
            last_review_id: None,
        }
    }
}
