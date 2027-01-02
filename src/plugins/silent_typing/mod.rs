//! Blocks outgoing typing indicators unless a channel is allowlisted.
mod page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        composer,
        http::{self, Action, Answer, Outgoing},
    },
    plugins::{CREDIT_HELIUM, Controls, Plugin},
};
use settings::{SETTINGS, Settings};

pub const PLUGIN: Plugin = Plugin {
    name: "SilentTyping",
    description: "Hide that you are typing",
    credit: CREDIT_HELIUM,
    needs: &[&composer::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(page::draw),
    ..Plugin::BASE
};

fn start() -> Result<(), String> {
    http::intercept(outgoing);
    composer::add_button(composer::Button {
        id: "waveycord-silent-typing",
        look: || button_look(&SETTINGS.get()),
        click: |_| SETTINGS.change(|settings| settings.is_enabled = !settings.is_enabled),
    });
    Ok(())
}

fn button_look(settings: &Settings) -> Option<composer::Look> {
    (settings.enabled && settings.show_icon).then_some(composer::Look {
        icon: "Keyboard",
        label: if settings.is_enabled {
            "Disable Silent Typing"
        } else {
            "Enable Silent Typing"
        },
        on: settings.is_enabled,
        status: None,
    })
}

fn typing_channel(path: &str) -> Option<&str> {
    let rest = path.split('?').next()?.strip_prefix("/channels/")?;
    let (channel_id, tail) = rest.split_once('/')?;
    let is_id = !channel_id.is_empty() && channel_id.bytes().all(|byte| byte.is_ascii_digit());
    (is_id && tail == "typing").then_some(channel_id)
}

fn is_allowed_channel(allowlist: &str, channel_id: &str) -> bool {
    !channel_id.is_empty()
        && allowlist
            .split(',')
            .map(str::trim)
            .any(|entry| !entry.is_empty() && entry == channel_id)
}

fn decide(settings: &Settings, method: &str, path: Option<&str>) -> Action {
    if !settings.enabled || !settings.is_enabled || method != "POST" {
        return Action::Pass;
    }
    let Some(channel_id) = path.and_then(typing_channel) else {
        return Action::Pass;
    };
    if is_allowed_channel(&settings.show_typing_in, channel_id) {
        return Action::Pass;
    }
    Action::Answer(Answer {
        status: 204,
        kind: String::new(),
        body: Vec::new(),
    })
}

fn outgoing(request: &Outgoing<'_>) -> Action {
    let settings = SETTINGS.get();
    decide(&settings, request.method, request.path())
}
