//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) static SETTINGS: Kept<Settings> = Kept::new("anonymise-file-names");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Method {
    Random,
    Consistent,
    Timestamp,
}

pub(super) const METHODS: [(&str, &str, Method); 3] = [
    ("random", "Random Characters", Method::Random),
    ("consistent", "Consistent", Method::Consistent),
    ("timestamp", "Timestamp", Method::Timestamp),
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) method: Method,
    /// How many random characters.
    pub(in crate::plugins) length: usize,
    pub(in crate::plugins) consistent: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            method: Method::Random,
            length: 7,
            consistent: "image".into(),
        }
    }
}
