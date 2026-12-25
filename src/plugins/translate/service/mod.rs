//! Has a text translated, by whatever the settings say.
mod deepl;
mod google;
mod kagi;
mod models;
mod rejected;
#[cfg(test)]
mod tests;

use crate::plugins::translate::{
    languages::deepl_to_google,
    settings::{Service, settings},
};
pub use deepl::{DEEPL_KEY, Refusal, deepl};
use google::google;
pub use kagi::{KAGI_SESSION, kagi};
use models::{by_model, mixed};
pub use rejected::{note_credential, rejected};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    /// The language it was in.
    pub from: String,
}

/// Told how far along a translation is.
pub type Progress<'a> = &'a (dyn Fn(&str) + Sync);

/// Translates `text` that was `received`, or is being sent.
pub fn translate(received: bool, text: &str, progress: Progress) -> Result<Translation, String> {
    // Its own copy, as this takes a while.
    let settings = settings().clone();
    let [from, to] = if received {
        &settings.received
    } else {
        &settings.sent
    };
    progress("Translating…");
    match settings.service {
        Service::Google => {
            progress("Connecting to Google Translate…");
            google(text, from, to)
        }
        Service::Deepl | Service::DeeplPro => {
            progress("Translating with DeepL…");
            let pro = settings.service == Service::DeeplPro;
            match deepl(&settings, pro, text, from, to) {
                Err(Refusal::Quota) => {
                    progress("DeepL's quota is used up. Translating with Google…");
                    google(text, deepl_to_google(from), deepl_to_google(to))
                }
                result => result.map_err(Refusal::explain),
            }
        }
        Service::Kagi => {
            progress("Translating with Kagi…");
            kagi(&settings, text, from, to)
        }
        Service::Ai => {
            let (provider, model) = settings
                .model(&settings.selected)
                .ok_or("Add an AI provider in Translate's settings.")?;
            progress(&format!(
                "Translating with {} / {}…",
                provider.name, model.model
            ));
            by_model(provider, model, text, from, to)
        }
        Service::Mixed => mixed(&settings, text, from, to, progress),
    }
}
