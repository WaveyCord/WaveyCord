//! Takes tracking out of links in messages as they are sent, by published rules.
mod links;
mod rules;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::http::{self, Action, Outgoing},
    plugins::{Controls, Plugin, outgoing},
};
use links::clean;
use rules::{PROVIDERS, load};
use settings::SETTINGS;
use std::sync::atomic::{AtomicBool, Ordering};

pub const PLUGIN: Plugin = Plugin {
    name: "ClearURLs",
    description: "Automatically removes tracking elements from URLs you send",
    required: false,
    lines: None,
    patches: &[],
    needs: &[],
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

static READY: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    crate::api::install()?;
    http::intercept(outgoing);
    load();
    READY.store(true, Ordering::Release);
    Ok(())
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
