//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("dont-round-my-timestamps");

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) enabled: bool,
}
