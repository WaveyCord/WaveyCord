//! DeepL.
use super::{Translation, rejected::note_credential};
use crate::{
    plugins::translate::{
        languages::{self, DEEPL},
        settings::Settings,
    },
    web,
};
use serde_json::json;

/// What the DeepL key and the Kagi session go by, beside the ids of providers.
pub const DEEPL_KEY: &str = "deepl-key";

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
