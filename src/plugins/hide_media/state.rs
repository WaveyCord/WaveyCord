//! Which messages have their media hidden.
use super::{
    enabled,
    keywords::{matches, parse},
    media::{Media, with_media},
};
use crate::storage;
use std::{
    collections::BTreeMap,
    io,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

/// The most messages whose shown or hidden state is remembered.
pub(super) const MAX_CHOICES: usize = 5000;

pub(super) static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::load()));

pub(super) struct State {
    pub(in crate::plugins) enabled: bool,
    pub(in crate::plugins) keywords: Vec<String>,
    /// Counts keyword changes, so messages know to look again.
    pub(in crate::plugins) revision: u64,
    /// Messages the user hid (`true`) or showed (`false`) by hand.
    pub(in crate::plugins) choices: BTreeMap<u64, bool>,
}

/// Whether message `id`'s media is hidden: as chosen by hand, else by keyword.
pub(super) fn hidden(id: u64) -> bool {
    with_media(id, |media| state().hidden(id, media)) == Some(true)
}

/// Whether message `id`'s media is hidden, or `None` where nothing can be.
pub(super) fn shown_on(id: u64) -> Option<bool> {
    if !enabled() {
        return None;
    }
    with_media(id, |media| state().hidden(id, media))
}

impl State {
    pub(in crate::plugins) fn load() -> Self {
        let read = |name: &str| storage::read(FILES, name).unwrap_or_default();
        Self {
            enabled: read("switch.txt").trim() != "off",
            keywords: parse(&read("keywords.txt")),
            revision: 0,
            choices: read("messages.txt")
                .lines()
                .filter_map(|line| {
                    let (id, state) = line.split_once(' ')?;
                    Some((id.parse().ok()?, state == "hidden"))
                })
                .collect(),
        }
    }

    pub(in crate::plugins) fn hidden(&self, id: u64, media: &mut Media) -> bool {
        if !self.enabled {
            return false;
        }
        if let Some(&hidden) = self.choices.get(&id) {
            return hidden;
        }
        match media.matched {
            Some((revision, matched)) if revision == self.revision => matched,
            _ => {
                let matched = self
                    .keywords
                    .iter()
                    .any(|keyword| matches(&media.text, keyword));
                media.matched = Some((self.revision, matched));
                matched
            }
        }
    }
}

pub(super) fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the plugin keeps its files.
pub(super) const FILES: &str = "hide-media";

pub(super) fn save(name: &str, contents: &str) -> io::Result<()> {
    storage::save(FILES, name, contents)
}
