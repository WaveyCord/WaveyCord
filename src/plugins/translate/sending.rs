//! Translates the user's own messages before Discord creates the local message or sends them.
use super::{
    service::{self, Translation},
    settings::settings,
};
use crate::api::send;
use std::sync::{
    Mutex, MutexGuard, PoisonError,
    atomic::{AtomicU64, Ordering},
};

/// How far along the translations of messages being sent are, by a number each.
pub(super) static SENDING: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());

pub(super) fn sending() -> MutexGuard<'static, Vec<(u64, String)>> {
    SENDING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Translates a message being sent, telling the chat bar how far along it is.
pub(super) fn translate_sent(text: &str) -> Result<Translation, String> {
    /// Takes its line out however the translation ends.
    struct Line(u64);
    impl Drop for Line {
        fn drop(&mut self) {
            sending().retain(|(number, _)| *number != self.0);
        }
    }
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let line = Line(NEXT.fetch_add(1, Ordering::Relaxed));
    sending().push((line.0, "Translating…".into()));
    service::translate(false, text, &|status| {
        for (number, known) in sending().iter_mut() {
            if *number == line.0 {
                status.clone_into(known);
            }
        }
    })
}

/// Translates `message` in place before Discord builds its optimistic message or queues HTTP.
pub(super) fn outgoing(message: &mut send::Message) {
    let on = {
        let settings = settings();
        settings.enabled && settings.automatic
    };
    if !on || message.content.trim().is_empty() {
        return;
    }
    match translate_sent(&message.content) {
        Ok(translation) => message.content = translation.text,
        // It leaves as it was written.
        Err(error) => {
            crate::log::line(format_args!("A message was sent untranslated: {error}"));
        }
    }
}
