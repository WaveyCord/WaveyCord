//! Answers requests with what the user wrote, before they reach Discord.
use super::settings::SETTINGS;
use crate::api::http::{Action, Answer, Outgoing};
use serde::{Deserialize, Serialize};

/// The method of an override that takes every one.
pub(super) const ANY: &str = "ANY";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Override {
    /// Tells it from the others, also once some are gone.
    pub(super) id: u64,
    pub(super) enabled: bool,
    /// Part of the address, or all of it where `*` stands for anything.
    pub(super) address: String,
    /// Or [`ANY`].
    pub(super) method: String,
    pub(super) status: u16,
    pub(super) body: String,
}

impl Default for Override {
    fn default() -> Self {
        Self {
            id: 0,
            enabled: true,
            address: String::new(),
            method: ANY.into(),
            status: 200,
            body: "{}".into(),
        }
    }
}

impl Override {
    fn takes(&self, method: &str, url: &str) -> bool {
        self.enabled
            && !self.address.is_empty()
            && (self.method == ANY || self.method == method)
            && matches(&self.address, url)
    }

    fn answer(&self) -> Answer {
        let json = serde_json::from_str::<serde::de::IgnoredAny>(&self.body).is_ok();
        Answer {
            status: self.status,
            kind: if json {
                "application/json"
            } else {
                "text/plain"
            }
            .into(),
            body: self.body.clone().into_bytes(),
        }
    }
}

pub(super) fn answer(outgoing: &Outgoing<'_>) -> Action {
    let settings = SETTINGS.get();
    if !settings.enabled {
        return Action::Pass;
    }
    let mut overrides = settings.overrides.iter();
    let found = overrides.find(|it| it.takes(outgoing.method, outgoing.url));
    found.map_or(Action::Pass, |found| Action::Answer(found.answer()))
}

/// Whether `url` has `address` in it, or is like it as a whole if that has a `*`.
fn matches(address: &str, url: &str) -> bool {
    let bare = |url: &str| {
        url.split_once("://")
            .map_or(url, |(_, rest)| rest)
            .to_owned()
    };
    let (address, url) = (bare(address), bare(url));
    let Some((start, rest)) = address.split_once('*') else {
        return url.contains(&address);
    };
    let Some(mut left) = url.strip_prefix(start) else {
        return false;
    };
    let mut parts = rest.split('*').collect::<Vec<_>>();
    let end = parts.pop().unwrap_or_default();
    for part in parts {
        let Some(at) = left.find(part) else {
            return false;
        };
        left = &left[at + part.len()..];
    }
    left.ends_with(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_match_in_part_or_with_stars_as_a_whole() {
        let url = "https://discord.com/api/v9/channels/12/messages?limit=50";
        for address in [
            "/channels/12/messages",
            url,
            "discord.com/*/messages*",
            "*limit=50",
            "https://discord.com/api/v*/channels/*/messages?limit=50",
        ] {
            assert!(matches(address, url), "{address}");
        }
        for address in [
            "/channels/13",
            "/channels/*",
            "discord.com/*/messages",
            "*x*",
        ] {
            assert!(!matches(address, url), "{address}");
        }
    }

    #[test]
    fn one_without_an_address_takes_nothing() {
        let mut rule = Override::default();
        assert!(!rule.takes("GET", "https://discord.com/"));
        rule.address = "discord.com".into();
        assert!(rule.takes("GET", "https://discord.com/"));
        rule.method = "POST".into();
        assert!(!rule.takes("GET", "https://discord.com/"));
    }
}
