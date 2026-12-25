//! AI models, alone or together.
use super::{
    Progress, Translation,
    deepl::{Refusal, deepl},
    google::{google, spoken},
    kagi::kagi,
};
use crate::plugins::translate::{
    ai, languages,
    settings::{Builtin, Model, Provider, Settings},
};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) fn by_model(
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

/// Asks `builtin`, whose codes for the languages may be others than Google's.
pub(super) fn by_builtin(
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
pub(super) fn mixed(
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
