//! Cleans links.
use super::rules::Provider;
use regex::Regex;
use std::sync::LazyLock;

/// A link as Discord finds them.
pub(super) static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"https?://[^\s<]+[^<.,:;"'>)|\]\s]"#).unwrap());

/// `text` with every link in it cleaned.
pub(super) fn clean(providers: &[Provider], text: &str) -> String {
    let link = |found: &regex::Captures<'_>| clean_link(providers, &found[0]);
    LINK.replace_all(text, link).into_owned()
}

pub(super) fn clean_link(providers: &[Provider], link: &str) -> String {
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
pub(super) fn without(link: &str, names: &[Regex]) -> String {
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
