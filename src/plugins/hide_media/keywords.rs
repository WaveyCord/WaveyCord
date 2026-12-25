//! The words that hide a message on their own.
use super::state::{save, state};
use crate::api::{
    App,
    modal::{self, Prompt},
};

/// Asks for the keywords in Discord's own modal.
pub fn edit_keywords(app: &App) {
    modal::ask(
        Prompt {
            title: "HideMedia Keywords",
            description: "Media is hidden in messages containing these words. Separate them \
                          with commas, and end one with * to match longer words too.",
            value: keywords(),
            save: Box::new(|text, app| {
                set_keywords(text);
                app.redraw_messages();
            }),
        },
        app,
    );
}

pub fn keywords() -> String {
    state().keywords.join(", ")
}

/// Takes over `text`'s comma-separated keywords.
pub(super) fn set_keywords(text: &str) {
    let mut state = state();
    state.keywords = parse(text);
    state.revision += 1;
    if let Err(error) = save("keywords.txt", &(state.keywords.join("\n") + "\n")) {
        eprintln!("[waveycord] HideMedia could not save: {error}");
    }
}

pub(super) fn parse(text: &str) -> Vec<String> {
    let mut keywords = Vec::new();
    for keyword in text.split([',', '\n']) {
        let keyword = keyword.trim().to_lowercase();
        if !keyword.trim_matches('*').is_empty() && !keywords.contains(&keyword) {
            keywords.push(keyword);
        }
    }
    keywords
}

/// Whether lowercase `text` has `keyword` as a word of its own. A `*` at an end
/// lets the word go on there. Scripts without letter case match anywhere.
pub(super) fn matches(text: &str, keyword: &str) -> bool {
    let word = keyword.trim_matches('*');
    let part_of_word = |c: char| c.is_lowercase() || c.is_ascii_digit();
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        (keyword.starts_with('*') || !before.is_some_and(part_of_word))
            && (keyword.ends_with('*') || !after.is_some_and(part_of_word))
    })
}
