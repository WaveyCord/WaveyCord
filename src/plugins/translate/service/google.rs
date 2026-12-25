//! Google Translate.
use super::Translation;
use crate::{
    plugins::translate::languages::{self, GOOGLE},
    web,
};

/// What a model is told a language is.
pub(super) fn spoken(code: &str) -> &str {
    if code == "auto" {
        return code;
    }
    languages::name(GOOGLE, code).unwrap_or(code)
}

pub(super) fn google(text: &str, from: &str, to: &str) -> Result<Translation, String> {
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
