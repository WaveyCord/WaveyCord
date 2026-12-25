//! Translates the user's own messages before they leave.
use super::{
    service::{self, Translation},
    settings::settings,
};
use crate::{
    api::http::{Action, Outgoing},
    plugins::outgoing,
};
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

/// Has a message of the user's wait for its translation before it leaves.
pub(super) fn outgoing(request: &Outgoing<'_>) -> Action {
    if request.method != "POST" || !request.path().is_some_and(outgoing::sends) {
        return Action::Pass;
    }
    let on = {
        let settings = settings();
        settings.enabled && settings.automatic
    };
    if !on {
        return Action::Pass;
    }
    let Ok(mut body) = serde_json::from_slice::<serde_json::Value>(request.body) else {
        return Action::Pass;
    };
    let Some(text) = body["content"].as_str().map(str::to_owned) else {
        return Action::Pass;
    };
    if text.trim().is_empty() {
        return Action::Pass;
    }
    Action::Wait(Box::new(move || {
        match translate_sent(&text) {
            Ok(translation) => {
                body["content"] = translation.text.into();
                Action::Change {
                    path: None,
                    body: Some(body.to_string().into_bytes()),
                }
            }
            // It leaves as it was written.
            Err(error) => {
                eprintln!("[waveycord] A message was sent untranslated: {error}");
                Action::Pass
            }
        }
    }))
}
