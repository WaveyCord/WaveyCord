//! Loads the rules on what to take out of which links.
use super::settings::SETTINGS;
use crate::web;
use regex::Regex;
use std::sync::{
    OnceLock,
    atomic::{AtomicBool, Ordering},
};

pub(super) const RULES: &str =
    "https://raw.githubusercontent.com/ClearURLs/Rules/master/data.min.json";

pub(super) static PROVIDERS: OnceLock<Vec<Provider>> = OnceLock::new();

pub(super) static LOADING: AtomicBool = AtomicBool::new(false);

/// What to do about the links that `url` matches.
pub(super) struct Provider {
    pub(in crate::plugins) url: Regex,
    pub(in crate::plugins) exceptions: Vec<Regex>,
    /// Whole names of parameters to remove.
    pub(in crate::plugins) parameters: Vec<Regex>,
    /// Parts of the link itself to remove.
    pub(in crate::plugins) raw: Vec<Regex>,
}

/// Gets the rules in the background, unless they are there or on their way.
pub(super) fn load() {
    if !SETTINGS.get().enabled || PROVIDERS.get().is_some() || LOADING.swap(true, Ordering::AcqRel)
    {
        return;
    }
    std::thread::spawn(|| {
        let rules = web::get(RULES, &[]).and_then(|answer| {
            let rules = answer.json().filter(|_| answer.status == 200);
            rules.ok_or_else(|| format!("status {}", answer.status))
        });
        match rules {
            Ok(rules) => {
                let _ = PROVIDERS.set(providers(&rules));
            }
            Err(error) => eprintln!("[waveycord] The rules of ClearURLs did not load: {error}"),
        }
        LOADING.store(false, Ordering::Release);
    });
}

pub(super) fn providers(rules: &serde_json::Value) -> Vec<Provider> {
    // Rules in a syntax that this lacks are left out.
    let list = |value: &serde_json::Value, whole: bool| {
        let rules = value.as_array().into_iter().flatten();
        let rules = rules.filter_map(|rule| rule.as_str());
        rules
            .filter_map(|rule| match whole {
                true => pattern(&format!("^(?:{rule})$")),
                false => pattern(rule),
            })
            .collect::<Vec<_>>()
    };
    let all = rules["providers"].as_object().into_iter().flatten();
    all.filter_map(|(_, rules)| {
        // These would have the whole link blocked, not cleaned.
        if rules["completeProvider"].as_bool() == Some(true) {
            return None;
        }
        let exceptions = list(&rules["exceptions"], false);
        // Without one of its exceptions it could break links.
        let known = rules["exceptions"].as_array().map_or(0, Vec::len);
        if exceptions.len() != known {
            return None;
        }
        let mut parameters = list(&rules["rules"], true);
        parameters.extend(list(&rules["referralMarketing"], true));
        Some(Provider {
            url: pattern(rules["urlPattern"].as_str()?)?,
            exceptions,
            parameters,
            raw: list(&rules["rawRules"], false),
        })
    })
    .collect()
}

pub(super) fn pattern(rule: &str) -> Option<Regex> {
    regex::RegexBuilder::new(rule)
        .case_insensitive(true)
        .build()
        .ok()
}
