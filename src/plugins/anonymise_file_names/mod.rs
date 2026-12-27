//! Gives uploaded files other names.
mod names;
mod page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::http::{self, Action, Outgoing},
    plugins::{Controls, Plugin, outgoing},
    ui::kit,
};
use names::rename;
use page::draw;
use serde_json::Value;
use settings::SETTINGS;
use std::sync::atomic::{AtomicBool, Ordering};

const NAME: &str = "AnonymiseFileNames";

pub const PLUGIN: Plugin = Plugin {
    name: NAME,
    description: "Anonymise uploaded file names",
    required: false,
    lines: None,
    patches: &[],
    needs: &[],
    start: Some(start),
    controls: Some(&Controls {
        ready: || READY.load(Ordering::Acquire),
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        settings: Some(|app| kit::open(NAME, app)),
    }),
    page: Some(draw),
};

static READY: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    crate::api::install()?;
    http::intercept(outgoing);
    READY.store(true, Ordering::Release);
    Ok(())
}

fn outgoing(request: &Outgoing<'_>) -> Action {
    let settings = SETTINGS.get().clone();
    if !settings.enabled || request.method != "POST" {
        return Action::Pass;
    }
    // Files are announced, uploaded elsewhere, then named again by the message, which
    // is all of a post in a forum but for its title.
    let parts = request.path().and_then(outgoing::parts).unwrap_or_default();
    let list = match parts[..] {
        ["attachments"] => "/files",
        ["messages"] => "/attachments",
        ["threads"] => "/message/attachments",
        _ => return Action::Pass,
    };
    let Ok(mut body) = serde_json::from_slice::<Value>(request.body) else {
        return Action::Pass;
    };
    if !rename(&mut body, list, &settings) {
        return Action::Pass;
    }
    Action::Change {
        path: None,
        body: Some(body.to_string().into_bytes()),
    }
}
