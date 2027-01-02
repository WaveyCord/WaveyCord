//! Takes tracking out of links in messages as they are sent, by published rules.
mod links;
mod rules;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        http::{self, Action, Outgoing},
        send,
    },
    plugins::{Controls, Plugin, outgoing},
};
use links::clean;
use rules::{PROVIDERS, load};
use settings::SETTINGS;

pub const PLUGIN: Plugin = Plugin {
    name: "ClearURLs",
    description: "Automatically removes tracking elements from URLs you send",
    needs: &[&send::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        enabled: || SETTINGS.get().enabled,
        switch: || {
            SETTINGS.change(|settings| settings.enabled = !settings.enabled);
            load();
        },
        ..Controls::BASE
    }),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    send::intercept(outgoing_send);
    http::intercept(outgoing_edit);
    load();
    Ok(())
}

fn outgoing_send(message: &mut send::Message) {
    if !SETTINGS.get().enabled {
        return;
    }
    let Some(providers) = PROVIDERS.get() else {
        load();
        return;
    };
    let cleaned = clean(providers, &message.content);
    if cleaned != message.content {
        message.content = cleaned;
    }
}

fn outgoing_edit(request: &Outgoing<'_>) -> Action {
    if request.method != "PATCH" || !SETTINGS.get().enabled {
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
