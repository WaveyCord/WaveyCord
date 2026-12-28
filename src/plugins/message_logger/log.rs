//! What is remembered of messages.
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{LazyLock, Mutex, MutexGuard, PoisonError},
};

/// How many messages are remembered, the latest drawn ones.
pub(super) const MOST: usize = 2000;

/// How many earlier texts of a message are kept.
pub(super) const MOST_EDITS: usize = 20;

pub(super) static LOG: LazyLock<Mutex<Log>> = LazyLock::new(Mutex::default);

/// What a message said before an edit, and when that was.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Edit {
    pub(in crate::plugins) content: String,
    pub(in crate::plugins) at: String,
}

#[derive(Default)]
pub(super) struct Log {
    /// Messages as they were last drawn, and their ids from the oldest on.
    pub(in crate::plugins) seen: HashMap<u64, Value>,
    pub(in crate::plugins) order: VecDeque<u64>,
    pub(in crate::plugins) deleted: HashSet<u64>,
    /// Deleted ones that were told not to look like it.
    pub(in crate::plugins) plain: HashSet<u64>,
    /// Deleted ones that were let go of. They may be drawn once more before Discord has
    /// removed them, which must not have them logged again.
    pub(in crate::plugins) gone: HashSet<u64>,
    /// When each edited message first said what is known of it.
    pub(in crate::plugins) since: HashMap<u64, String>,
    /// What each edited message said before, the oldest first.
    pub(in crate::plugins) edits: HashMap<u64, Vec<Edit>>,
}

impl Log {
    /// Remembers `message`, and what it said if that has changed.
    #[cfg(test)]
    pub(in crate::plugins) fn note(&mut self, id: u64, message: &Value, edits: bool) {
        self.note_with(id, message, || edits);
    }

    /// Remembers `message`, asking `edits` only when its content actually changed.
    pub(in crate::plugins) fn note_with(
        &mut self,
        id: u64,
        message: &Value,
        edits: impl FnOnce() -> bool,
    ) {
        if self.gone.contains(&id) {
            return;
        }
        let Some(before) = self.seen.get_mut(&id) else {
            self.seen.insert(id, message.clone());
            self.order.push_back(id);
            if self.order.len() > MOST {
                self.forget_oldest();
            }
            return;
        };
        if before["content"] == message["content"] {
            return;
        }
        let said = before["content"].as_str().unwrap_or_default().to_owned();
        let since = said_at(before);
        *before = message.clone();
        if !message["edited_timestamp"].is_null() && !said.is_empty() && edits() {
            self.since.entry(id).or_insert(since);
            let texts = self.edits.entry(id).or_default();
            texts.push(Edit {
                content: said,
                at: message["edited_timestamp"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            });
            if texts.len() > MOST_EDITS {
                self.since.insert(id, texts.remove(0).at);
            }
        }
    }

    pub(in crate::plugins) fn forget_oldest(&mut self) {
        if let Some(oldest) = self.order.pop_front() {
            self.seen.remove(&oldest);
            self.edits.remove(&oldest);
            self.since.remove(&oldest);
            self.deleted.remove(&oldest);
            self.plain.remove(&oldest);
        }
    }

    /// All that the message `id` is known to have said and since when, the last being what
    /// it says now.
    pub(in crate::plugins) fn history(&self, id: u64) -> Option<Vec<Edit>> {
        let now = self.seen.get(&id)?;
        let edits = self.edits.get(&id).map_or(&[][..], Vec::as_slice);
        let first = self.since.get(&id).cloned();
        let since = [first.unwrap_or_else(|| said_at(now))];
        let since = since
            .into_iter()
            .chain(edits.iter().map(|edit| edit.at.clone()));
        let said = edits.iter().map(|edit| edit.content.clone());
        let said = said.chain([now["content"].as_str().unwrap_or_default().to_owned()]);
        let states = said.zip(since).map(|(content, at)| Edit { content, at });
        Some(states.collect())
    }

    /// The messages of `channel` of which something is logged.
    pub(in crate::plugins) fn of_channel(&self, channel: u64) -> Vec<u64> {
        let logged = self.deleted.iter().chain(self.edits.keys());
        let within = logged.filter(|id| {
            let message = self.seen.get(id);
            message.and_then(|it| it["channel_id"].as_str()?.parse().ok()) == Some(channel)
        });
        within
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect()
    }

    /// Lets go of what was logged of a message, and gives it if it was deleted.
    pub(in crate::plugins) fn clear(&mut self, id: u64) -> Option<Value> {
        self.edits.remove(&id);
        self.since.remove(&id);
        self.plain.remove(&id);
        if !self.deleted.remove(&id) {
            return None;
        }
        // No longer known, so it is not kept again.
        self.gone.insert(id);
        self.order.retain(|known| *known != id);
        self.seen.remove(&id)
    }
}

/// Since when a message says what it does.
fn said_at(message: &Value) -> String {
    let edited = message["edited_timestamp"].as_str();
    let at = edited.or_else(|| message["timestamp"].as_str());
    at.unwrap_or_default().to_owned()
}

pub(super) fn log() -> MutexGuard<'static, Log> {
    LOG.lock().unwrap_or_else(PoisonError::into_inner)
}
