//! Adds a chat bar toggle to send messages silently.
mod page;
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{composer, send},
    plugins::{CREDIT_HELIUM, Controls, Plugin},
};
use settings::{SETTINGS, Settings};
use std::sync::atomic::{AtomicBool, Ordering};

pub const PLUGIN: Plugin = Plugin {
    name: "SilentMessageToggle",
    description: "Adds a button to the chat bar to toggle sending a silent message.",
    credit: CREDIT_HELIUM,
    needs: &[&composer::PATCH, &send::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    page: Some(page::draw),
    ..Plugin::BASE
};

static ACTIVE: AtomicBool = AtomicBool::new(false);

fn start() -> Result<(), String> {
    composer::add_button(composer::Button {
        id: "waveycord-silent-message",
        look: || button_look(&SETTINGS.get(), ACTIVE.load(Ordering::Acquire)),
        click: |_| {
            ACTIVE.fetch_xor(true, Ordering::AcqRel);
        },
    });
    send::intercept(outgoing);
    Ok(())
}

fn button_look(settings: &Settings, active: bool) -> Option<composer::Look> {
    settings.enabled.then_some(composer::Look {
        icon: if active { "BellZ" } else { "BellSlash" },
        label: if active {
            "Disable Silent Message"
        } else {
            "Enable Silent Message"
        },
        on: active,
        status: None,
    })
}

fn clear_active() {
    ACTIVE.store(false, Ordering::Release);
}

fn apply(settings: &Settings, active: &AtomicBool, message: &mut send::Message) {
    if !settings.enabled || !active.load(Ordering::Acquire) {
        return;
    }
    message.flags |= send::SUPPRESS_NOTIFICATIONS;
    if settings.auto_disable {
        active.store(false, Ordering::Release);
    }
}

fn outgoing(message: &mut send::Message) {
    let settings = SETTINGS.get();
    apply(&settings, &ACTIVE, message);
}
