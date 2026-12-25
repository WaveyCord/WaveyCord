//! A native take on Vencord's GifProviderSwitcher (GPL-3.0-or-later).
use super::{Controls, Plugin};
use crate::{
    api::http::{self, Action, Outgoing},
    storage::Kept,
    ui::kit::{self, Page},
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};

const NAME: &str = "GifProviderSwitcher";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Allows you to use Tenor or Giphy GIF search instead of Klipy",
    required: false,
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|_| kit::open(NAME)),
    }),
    page: Some(draw),
};

const PROVIDERS: [(&str, &str); 2] = [("tenor", "Tenor"), ("giphy", "Giphy")];

static READY: AtomicBool = AtomicBool::new(false);
static SETTINGS: Kept<Settings> = Kept::new("gif-provider-switcher");

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    enabled: bool,
    provider: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: PROVIDERS[0].0.into(),
        }
    }
}

fn start() -> Result<(), String> {
    crate::api::install()?;
    http::intercept(outgoing);
    READY.store(true, Ordering::Release);
    Ok(())
}

fn draw(page: &mut Page) {
    let chosen = SETTINGS.get().provider.clone();
    page.select(
        "provider",
        "GIF provider",
        "",
        &PROVIDERS,
        &chosen,
        |id, _| {
            SETTINGS.change(|settings| settings.provider = id.to_owned());
        },
    );
}

/// The id and the name of who to ask, if not whom Discord would.
fn provider() -> Option<(&'static str, &'static str)> {
    let settings = SETTINGS.get();
    // Only one of ours, as the file may say anything.
    let mut providers = PROVIDERS.into_iter();
    let provider = providers.find(|(id, _)| *id == settings.provider);
    provider.filter(|_| settings.enabled)
}

fn outgoing(request: &Outgoing<'_>) -> Action {
    let Some(path) = request
        .path()
        .filter(|path| request.method == "GET" && path.starts_with("/gifs/"))
    else {
        return Action::Pass;
    };
    match provider() {
        Some((provider, _)) => Action::Change {
            path: Some(with_provider(path, provider)),
            body: None,
        },
        None => Action::Pass,
    }
}

/// `path` asking `provider`, whichever it asked before.
fn with_provider(path: &str, provider: &str) -> String {
    let (page, query) = path.split_once('?').unwrap_or((path, ""));
    let mut pairs = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("provider="))
        .collect::<Vec<_>>();
    let provider = format!("provider={provider}");
    pairs.push(&provider);
    format!("{page}?{}", pairs.join("&"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_ask_the_chosen_provider() {
        for (before, after) in [
            ("/gifs/trending", "/gifs/trending?provider=tenor"),
            ("/gifs/search?q=a", "/gifs/search?q=a&provider=tenor"),
            (
                "/gifs/search?provider=klipy&q=a",
                "/gifs/search?q=a&provider=tenor",
            ),
        ] {
            assert_eq!(with_provider(before, "tenor"), after);
        }
    }
}
