//! What providers need to be used.
use super::checks::{Check, check, checks, unchecked};
use crate::{
    plugins::translate::{
        service::{self, DEEPL_KEY, KAGI_SESSION, Refusal, rejected},
        settings::{Settings, change, settings},
    },
    ui::kit::{Choice, Page},
};

/// A field for a key, how the key is doing, and a button that checks it. A key that
/// is kept never shows again.
pub(super) fn credential(
    page: &mut Page,
    id: &str,
    title: &str,
    key: &str,
    save: impl FnOnce(&str),
    test: impl Fn() -> Result<(), String> + Clone + Send + 'static,
) {
    let state = checks().as_ref().and_then(|checks| checks.get(id).cloned());
    let about = match &state {
        Some(Check::Running) => "Checking…",
        Some(Check::Works) => "API key works.",
        Some(Check::Failed(error)) => error,
        None if rejected(id) => "It was turned down last time and may have expired.",
        None if key.trim().is_empty() => "Not set.",
        None => "Saved. Type a new one to replace it.",
    };
    page.field(&format!("key-{id}"), title, about, "", |typed| {
        unchecked(id);
        save(typed);
    });
    if matches!(state, Some(Check::Running)) {
        page.changing();
    } else if !key.trim().is_empty() {
        let (id, name) = (id.to_owned(), format!("check-{id}"));
        page.buttons(vec![Choice::new(
            &name,
            "Check API key",
            false,
            move |_| {
                check(&id, test.clone());
            },
        )]);
    }
}

pub(super) fn deepl(page: &mut Page, now: &Settings) {
    credential(
        page,
        DEEPL_KEY,
        "DeepL API key",
        &now.deepl_key,
        |key| change(|settings| settings.deepl_key = key.to_owned()),
        || {
            let settings = settings().clone();
            // The keys of the free plan end in this.
            let pro = !settings.deepl_key.trim().ends_with(":fx");
            let result = service::deepl(&settings, pro, "Hello.", "en", "fr");
            result.map(|_| ()).map_err(Refusal::explain)
        },
    );
}

pub(super) fn kagi(page: &mut Page, now: &Settings) {
    credential(
        page,
        KAGI_SESSION,
        "Kagi session",
        &now.kagi_session,
        |token| change(|settings| settings.kagi_session = token.to_owned()),
        || {
            let settings = settings().clone();
            service::kagi(&settings, "Hello.", "en_us", "fr").map(|_| ())
        },
    );
}
