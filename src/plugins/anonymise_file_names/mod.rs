//! Gives uploaded files other names.
mod names;
mod page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::http::{self, Action, Outgoing},
    plugins::{Controls, Plugin, outgoing},
};
use names::rename;
use page::draw;
use serde_json::Value;
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "AnonymiseFileNames",
    description: "Anonymise uploaded file names",
    start: Some(start),
    controls: Some(&Controls {
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(draw),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    http::intercept(outgoing);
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
