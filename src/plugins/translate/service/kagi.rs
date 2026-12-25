//! Kagi.
use super::{Translation, rejected::note_credential};
use crate::{plugins::translate::settings::Settings, web};
use serde_json::json;

pub const KAGI_SESSION: &str = "kagi-session";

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
