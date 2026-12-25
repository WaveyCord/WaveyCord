//! Has a text translated, by whatever the settings say.
use super::{
    ai,
    languages::{self, DEEPL, GOOGLE, deepl_to_google},
    settings::{Builtin, Model, Provider, Service, Settings, settings},
};
use crate::web;
use serde_json::json;
use std::{
    collections::HashSet,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    /// The language it was in.
    pub from: String,
}

/// Told how far along a translation is.
pub type Progress<'a> = &'a (dyn Fn(&str) + Sync);

/// What the DeepL key and the Kagi session go by, beside the ids of providers.
pub const DEEPL_KEY: &str = "deepl-key";
pub const KAGI_SESSION: &str = "kagi-session";

/// The credentials that were last turned down.
static REJECTED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// Notes whether the credential `id` was turned down.
pub fn note_credential(id: &str, rejected: bool) {
    let mut known = REJECTED.lock().unwrap_or_else(PoisonError::into_inner);
    let known = known.get_or_insert_default();
    if rejected {
        known.insert(id.to_owned());
    } else {
        known.remove(id);
    }
}

pub fn rejected(id: &str) -> bool {
    let known = REJECTED.lock().unwrap_or_else(PoisonError::into_inner);
    known.as_ref().is_some_and(|known| known.contains(id))
}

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

/// What a model is told a language is.
fn spoken(code: &str) -> &str {
    if code == "auto" {
        return code;
    }
    languages::name(GOOGLE, code).unwrap_or(code)
}

fn by_model(
    provider: &Provider,
    model: &Model,
    text: &str,
    from: &str,
    to: &str,
) -> Result<Translation, String> {
    let text = ai::translate(provider, model, text, spoken(from), spoken(to))?;
    let from = if from == "auto" { "Auto" } else { spoken(from) };
    Ok(Translation {
        text,
        from: from.to_owned(),
    })
}

fn google(text: &str, from: &str, to: &str) -> Result<Translation, String> {
    /// A public one, which goes with every request.
    const KEY: &str = "AIzaSyDLEeFI5OtFBwYBIoK_jj5m32rZK5CkCXA";
    let answer = web::get(
        "https://translate-pa.googleapis.com/v1/translate",
        &[
            ("params.client", "gtx"),
            ("dataTypes", "TRANSLATION"),
            ("key", KEY),
            ("query.sourceLanguage", from),
            ("query.targetLanguage", to),
            ("query.text", text),
        ],
    )?;
    if answer.status != 200 {
        return Err(format!("Google Translate failed with {}.", answer.status));
    }
    let answer = answer
        .json()
        .ok_or("Google Translate gave no translation.")?;
    let text = answer["translation"]
        .as_str()
        .ok_or("Google Translate gave no translation.")?;
    let from = answer["sourceLanguage"].as_str().unwrap_or(from);
    Ok(Translation {
        text: text.to_owned(),
        from: spoken(from).to_owned(),
    })
}

/// Why DeepL did not translate.
pub enum Refusal {
    /// It has translated as much as the plan has.
    Quota,
    Other(String),
}

impl Refusal {
    pub fn explain(self) -> String {
        match self {
            Self::Quota => "DeepL's quota is used up.".into(),
            Self::Other(why) => why,
        }
    }
}

pub fn deepl(
    settings: &Settings,
    pro: bool,
    text: &str,
    from: &str,
    to: &str,
) -> Result<Translation, Refusal> {
    let other = |why: &str| Refusal::Other(why.to_owned());
    let key = settings.deepl_key.trim();
    if key.is_empty() {
        return Err(other("Enter a DeepL API key in Translate's settings."));
    }
    let url = if pro {
        "https://api.deepl.com/v2/translate"
    } else {
        "https://api-free.deepl.com/v2/translate"
    };
    let mut body = json!({ "text": [text], "target_lang": to });
    // It detects the language where none is named, and tells no variants apart.
    let from = from.split('-').next().unwrap_or_default();
    if !from.is_empty() {
        body["source_lang"] = from.into();
    }
    let key = format!("DeepL-Auth-Key {key}");
    let answer = web::post(url, &[("authorization", &key)], &body).map_err(Refusal::Other)?;
    match answer.status {
        200 => note_credential(DEEPL_KEY, false),
        401 | 403 => {
            note_credential(DEEPL_KEY, true);
            return Err(other(
                "The DeepL API key is invalid, expired, or for a different plan.",
            ));
        }
        456 => return Err(Refusal::Quota),
        status => return Err(Refusal::Other(format!("DeepL failed with {status}."))),
    }
    let answer = answer.json().unwrap_or_default();
    let first = &answer["translations"][0];
    let text = first["text"]
        .as_str()
        .ok_or_else(|| other("DeepL gave no translation."))?;
    let from = first["detected_source_language"].as_str().unwrap_or(from);
    Ok(Translation {
        text: text.to_owned(),
        from: languages::name(DEEPL, from).unwrap_or(from).to_owned(),
    })
}

pub fn kagi(settings: &Settings, text: &str, from: &str, to: &str) -> Result<Translation, String> {
    let session = settings.kagi_session.trim();
    if session.is_empty() {
        return Err("Enter a Kagi session token in Translate's settings.".into());
    }
    let answer = web::post(
        "https://translate.kagi.com/api/translate",
        &[("cookie", &format!("kagi_session={session}"))],
        &json!({ "text": text, "from": from, "to": to, "model": "standard" }),
    )?;
    match answer.status {
        200 => note_credential(KAGI_SESSION, false),
        401 => {
            note_credential(KAGI_SESSION, true);
            return Err("The Kagi session is invalid or expired.".into());
        }
        status => return Err(format!("Kagi failed with {status}.")),
    }
    let answer = answer.json().ok_or("Kagi gave no translation.")?;
    let text = answer["translation"]
        .as_str()
        .ok_or("Kagi gave no translation.")?;
    let from = answer["detected_language"]["label"]
        .as_str()
        .unwrap_or(from);
    Ok(Translation {
        text: text.to_owned(),
        from: from.to_owned(),
    })
}

/// Asks `builtin`, whose codes for the languages may be others than Google's.
fn by_builtin(
    settings: &Settings,
    builtin: Builtin,
    text: &str,
    from: &str,
    to: &str,
) -> Result<Translation, String> {
    match builtin {
        Builtin::Google => google(text, from, to),
        Builtin::Deepl | Builtin::DeeplPro => {
            let unsupported = "DeepL does not support the selected language.";
            let from = languages::google_to_deepl(from).ok_or(unsupported)?;
            let to = languages::google_to_deepl(to).ok_or(unsupported)?;
            let pro = builtin == Builtin::DeeplPro;
            deepl(settings, pro, text, from, to).map_err(Refusal::explain)
        }
        Builtin::Kagi => {
            let [from, to] = [from, to].map(languages::google_to_kagi);
            kagi(settings, text, &from, &to)
        }
    }
}

/// Asks every source at once, then has a model choose the best translation.
fn mixed(
    settings: &Settings,
    text: &str,
    from: &str,
    to: &str,
    progress: Progress,
) -> Result<Translation, String> {
    let mut sources = settings.sources.clone();
    sources.sort();
    sources.dedup();
    let count = sources.len();
    if count < 2 {
        return Err("Choose at least two translation sources for Mixed mode.".into());
    }
    progress(&format!("Translating with {count} sources…"));
    let finished = AtomicUsize::new(0);
    let ask = |source: &str| {
        let builtin = Builtin::ALL
            .into_iter()
            .find(|builtin| builtin.id() == source);
        let result = match builtin {
            Some(builtin) => by_builtin(settings, builtin, text, from, to),
            None => settings
                .models()
                .find(|(_, model)| model.id == source)
                .ok_or_else(|| "A selected AI model was removed.".to_owned())
                .and_then(|(provider, model)| by_model(provider, model, text, from, to)),
        };
        let done = finished.fetch_add(1, Ordering::Relaxed) + 1;
        progress(&format!("Finished {done} of {count} sources…"));
        result.ok().filter(|found| !found.text.trim().is_empty())
    };
    let found = std::thread::scope(|scope| {
        let asked = sources
            .iter()
            .map(|source| scope.spawn(|| ask(source)))
            .collect::<Vec<_>>();
        asked
            .into_iter()
            .filter_map(|asked| asked.join().ok().flatten())
            .collect::<Vec<_>>()
    });
    let Some(first) = found.first() else {
        return Err("All translation sources failed. Check their keys and try again.".into());
    };
    if found.iter().all(|other| other.text == first.text) {
        return Ok(first.clone());
    }
    let judged = settings
        .model(&settings.judge)
        .ok_or_else(|| "There is no judge.".to_owned())
        .and_then(|(provider, model)| {
            progress(&format!(
                "Comparing translations with {} / {}…",
                provider.name, model.model
            ));
            let texts = found
                .iter()
                .map(|one| one.text.as_str())
                .collect::<Vec<_>>();
            ai::judge(provider, model, text, spoken(from), spoken(to), &texts)
        });
    if let Ok(best) = judged {
        return Ok(found[best].clone());
    }
    progress("The judge failed. Translating with the fallback…");
    by_builtin(settings, settings.fallback, text, from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Asks the real one: `cargo test -- --ignored google_translates`.
    #[test]
    #[ignore = "needs the network"]
    fn google_translates() {
        let found = google("Good morning", "auto", "fr").unwrap();
        assert_eq!(found.from, "English");
        assert!(
            found.text.to_lowercase().contains("bonjour"),
            "{}",
            found.text
        );
    }

    #[test]
    fn mixed_mode_needs_two_sources() {
        let settings = Settings {
            sources: vec!["google".into(), "google".into()],
            ..Settings::default()
        };
        let error = mixed(&settings, "Hi", "auto", "fr", &|_| {}).unwrap_err();
        assert!(error.contains("two"));
    }

    #[test]
    fn keys_are_asked_for_before_anything_is_sent() {
        let settings = Settings::default();
        assert!(deepl(&settings, false, "Hi", "", "fr").is_err());
        assert!(kagi(&settings, "Hi", "auto", "fr").is_err());
        let (provider, model) = settings.model("").unwrap();
        assert!(by_model(provider, model, "Hi", "auto", "fr").is_err());
    }
}
