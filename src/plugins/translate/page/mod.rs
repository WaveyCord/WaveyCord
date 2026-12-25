//! The plugin's settings, on Discord's own elements.
mod checks;
mod keys;
mod languages;
mod providers;
#[cfg(test)]
mod tests;

use crate::{
    plugins::translate::settings::{Service, change, settings},
    ui::kit::Page,
};
use keys::{deepl, kagi};
use languages::language;
use providers::{mixed, models, providers};

const SERVICES: [(&str, &str, Service); 6] = [
    ("google", "Google Translate", Service::Google),
    ("deepl", "DeepL Free - API key required", Service::Deepl),
    (
        "deepl-pro",
        "DeepL Pro - API key required",
        Service::DeeplPro,
    ),
    ("kagi", "Kagi Translate - API key required", Service::Kagi),
    ("ai", "AI - API key required", Service::Ai),
    ("mixed", "Mixed - AI API key required", Service::Mixed),
];

pub fn draw(page: &mut Page) {
    // Its own copy, as what the page does changes the settings.
    let now = settings().clone();
    let chosen = SERVICES
        .iter()
        .find(|(.., service)| *service == now.service);
    page.select(
        "service",
        "Translation provider",
        "The text of a message goes to the provider you choose.",
        &SERVICES.map(|(id, label, _)| (id, label)),
        chosen.map_or("", |(id, ..)| id),
        |id, _| {
            if let Some((.., service)) = SERVICES.iter().find(|(known, ..)| *known == id) {
                change(|settings| settings.choose(*service));
            }
        },
    );
    match now.service {
        Service::Google => {}
        Service::Deepl | Service::DeeplPro => deepl(page, &now),
        Service::Kagi => kagi(page, &now),
        Service::Ai => {
            models(
                page,
                &now,
                "model",
                "Model",
                &now.selected,
                |settings, id| {
                    settings.selected = id;
                },
            );
        }
        Service::Mixed => mixed(page, &now),
    }
    page.toggle(
        "automatic",
        "Auto Translate",
        "Automatically translate your messages before sending. You can also click the translate \
         button in the chat bar to toggle this.",
        now.automatic,
        |_| change(|settings| settings.automatic = !settings.automatic),
    );
    page.divider();
    let list = now.languages();
    language(
        page,
        list,
        "received-from",
        "Language incoming messages are translated from",
        &now.received[0],
        |settings, code| settings.received[0] = code,
    );
    language(
        page,
        list,
        "received-to",
        "Language incoming messages are translated to",
        &now.received[1],
        |settings, code| settings.received[1] = code,
    );
    language(
        page,
        list,
        "sent-from",
        "Language your messages are translated from",
        &now.sent[0],
        |settings, code| settings.sent[0] = code,
    );
    language(
        page,
        list,
        "sent-to",
        "Language your messages are translated to",
        &now.sent[1],
        |settings, code| settings.sent[1] = code,
    );
    if matches!(now.service, Service::Ai | Service::Mixed) {
        providers(page, &now);
    }
}
