//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("unsuppress-embeds");

#[derive(Clone, Default, Serialize, Deserialize)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
}
