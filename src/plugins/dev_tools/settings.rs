//! What the plugin keeps between runs.
use super::overrides::Override;
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("dev-tools");

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(super) enabled: bool,
    pub(super) overrides: Vec<Override>,
    /// Whether requests that are noise are listed too.
    pub(super) noise: bool,
}
