//! A native take on Vencord's ClearURLs (GPL-3.0-or-later), with the rules that the
//! ClearURLs project publishes.
use super::{Controls, Plugin, outgoing};
use crate::{
    api::http::{self, Action, Outgoing},
    storage::Kept,
    web,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::{
    LazyLock, OnceLock,
    atomic::{AtomicBool, Ordering},
};

pub const PLUGIN: Plugin = Plugin {
    name: "ClearURLs",
    description: "Automatically removes tracking elements from URLs you send",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || SETTINGS.get().enabled,
        switch: || {
            SETTINGS.change(|settings| settings.enabled = !settings.enabled);
            load();
        },
        settings: None,
    }),
    page: None,
};

const RULES: &str = "https://raw.githubusercontent.com/ClearURLs/Rules/master/data.min.json";

static READY: AtomicBool = AtomicBool::new(false);
static SETTINGS: Kept<Settings> = Kept::new("clear-urls");
static PROVIDERS: OnceLock<Vec<Provider>> = OnceLock::new();
static LOADING: AtomicBool = AtomicBool::new(false);
/// A link as Discord finds them.
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<]+[^<.,:;"'>)|\]\s]"#).unwrap());

#[derive(Clone, Default, Serialize, Deserialize)]
struct Settings {
    enabled: bool,
}

/// What to do about the links that `url` matches.
struct Provider {
    url: Regex,
    exceptions: Vec<Regex>,
    /// Whole names of parameters to remove.
    parameters: Vec<Regex>,
    /// Parts of the link itself to remove.
    raw: Vec<Regex>,
}

fn start() -> Result<(), String> {
    crate::api::install()?;
    http::intercept(outgoing);
    load();
    READY.store(true, Ordering::Release);
    Ok(())
}

/// Gets the rules in the background, unless they are there or on their way.
fn load() {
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

fn providers(rules: &serde_json::Value) -> Vec<Provider> {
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

fn pattern(rule: &str) -> Option<Regex> {
    regex::RegexBuilder::new(rule)
        .case_insensitive(true)
        .build()
        .ok()
}

fn outgoing(request: &Outgoing<'_>) -> Action {
    if !SETTINGS.get().enabled {
        return Action::Pass;
    }
    let Some(mut body) = outgoing::message(request) else {
        return Action::Pass;
    };
    let Some(providers) = PROVIDERS.get() else {
        load();
        return Action::Pass;
    };
    let Some(text) = body["content"].as_str() else {
        return Action::Pass;
    };
    let cleaned = clean(providers, text);
    if cleaned == text {
        return Action::Pass;
    }
    body["content"] = cleaned.into();
    Action::Change {
        path: None,
        body: Some(body.to_string().into_bytes()),
    }
}

/// `text` with every link in it cleaned.
fn clean(providers: &[Provider], text: &str) -> String {
    let link = |found: &regex::Captures<'_>| clean_link(providers, &found[0]);
    LINK.replace_all(text, link).into_owned()
}

fn clean_link(providers: &[Provider], link: &str) -> String {
    let mut link = link.to_owned();
    for provider in providers {
        if !provider.url.is_match(&link)
            || provider.exceptions.iter().any(|one| one.is_match(&link))
        {
            continue;
        }
        for raw in &provider.raw {
            link = raw.replace_all(&link, "").into_owned();
        }
        link = without(&link, &provider.parameters);
    }
    link
}

/// `link` without the parameters whose names are in `names`.
fn without(link: &str, names: &[Regex]) -> String {
    let (rest, fragment) = match link.find('#') {
        Some(at) => link.split_at(at),
        None => (link, ""),
    };
    let Some((page, query)) = rest.split_once('?') else {
        return link.to_owned();
    };
    let kept = query
        .split('&')
        .filter(|pair| {
            let name = pair.split('=').next().unwrap_or_default();
            !names.iter().any(|rule| rule.is_match(name))
        })
        .collect::<Vec<_>>();
    if kept.len() == query.split('&').count() {
        return link.to_owned();
    }
    let mark = if kept.is_empty() { "" } else { "?" };
    format!("{page}{mark}{}{fragment}", kept.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn rules() -> Vec<Provider> {
        providers(&json!({ "providers": {
            "all": {
                "urlPattern": ".*", "completeProvider": false,
                "rules": ["(?:%3F)?utm(?:_[a-z_]*)?", "fbclid"], "rawRules": [],
                "exceptions": ["^https?://keep\\.example/"],
            },
            "shop": {
                "urlPattern": "^https?://shop\\.example", "completeProvider": false,
                "rules": [], "rawRules": ["/ref=[^/?]*"], "referralMarketing": ["tag"],
            },
            "ads": { "urlPattern": "ads", "completeProvider": true },
            "odd": { "urlPattern": ".*", "rules": ["id"], "exceptions": ["(?!x)"] },
        }}))
    }

    #[test]
    fn links_lose_what_tracks_them_and_nothing_else() {
        for (before, after) in [
            ("https://a.b/?utm_source=x", "https://a.b/"),
            (
                "https://a.b/?id=1&utm_source=x&q=2#top",
                "https://a.b/?id=1&q=2#top",
            ),
            ("see https://a.b/?FBCLID=1, ok", "see https://a.b/, ok"),
            ("<https://a.b/?fbclid=1>", "<https://a.b/>"),
            (
                "https://shop.example/x/ref=abc?tag=me&n=1",
                "https://shop.example/x?n=1",
            ),
            (
                "https://keep.example/?utm_source=x",
                "https://keep.example/?utm_source=x",
            ),
            (
                "https://ads.b/?id=1&fbclidx=2",
                "https://ads.b/?id=1&fbclidx=2",
            ),
            ("no links, utm_source=x", "no links, utm_source=x"),
        ] {
            assert_eq!(clean(&rules(), before), after);
        }
    }

    #[test]
    #[ignore = "needs the network"]
    fn published_rules_work() {
        let answer = web::get(RULES, &[]).unwrap();
        let rules = answer.json().unwrap();
        let listed = rules["providers"].as_object().unwrap().len();
        let providers = providers(&rules);
        println!("{} of {listed} providers", providers.len());
        assert!(providers.len() * 10 > listed * 8);
        assert_eq!(
            clean(&providers, "https://example.com/a?utm_source=x&id=1"),
            "https://example.com/a?id=1"
        );
    }
}
