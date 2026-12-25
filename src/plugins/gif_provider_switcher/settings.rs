//! What the plugin keeps between runs.
use crate::storage::Kept;
use serde::{Deserialize, Serialize};

pub(super) const PROVIDERS: [(&str, &str); 2] = [("tenor", "Tenor"), ("giphy", "Giphy")];

pub(super) static SETTINGS: Kept<Settings> = Kept::new("gif-provider-switcher");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Settings {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) provider: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: PROVIDERS[0].0.into(),
        }
    }
}

/// The id and the name of who to ask, if not whom Discord would.
pub(super) fn provider() -> Option<(&'static str, &'static str)> {
    let settings = SETTINGS.get();
    // Only one of ours, as the file may say anything.
    let mut providers = PROVIDERS.into_iter();
    let provider = providers.find(|(id, _)| *id == settings.provider);
    provider.filter(|_| settings.enabled)
}
