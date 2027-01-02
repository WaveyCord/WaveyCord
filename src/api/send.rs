//! Modifies outgoing messages inside Discord's `send_message` path before the
//! optimistic local message is created or the HTTP request is queued.
use crate::{
    engine::{
        find::send,
        patch::{Patch, function},
    },
    guard::{self, Part},
};
use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Mutex, OnceLock, PoisonError, RwLock},
};

/// Message flag that suppresses push/desktop notifications (`@silent`).
pub const SUPPRESS_NOTIFICATIONS: u64 = 1 << 12;

/// How many rewritten outgoing strings stay pinned in memory so `send_message`
/// can copy them into both the optimistic message and the HTTP payload.
const KEEP: usize = 64;

/// Output of Discord's pre-send content parser (`(&str, u64)`).
#[repr(C)]
struct Parsed {
    ptr: *const u8,
    len: usize,
    flags: u64,
}

type ParseFn = unsafe extern "C" fn(*mut Parsed, *const u8, usize) -> *mut Parsed;

static PARSE: OnceLock<ParseFn> = OnceLock::new();
static INTERCEPTS: RwLock<Vec<Intercept>> = RwLock::new(Vec::new());
static KEPT: Mutex<VecDeque<Box<str>>> = Mutex::new(VecDeque::new());

/// A message about to be sent, after Discord has stripped any `@silent` prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub content: String,
    pub flags: u64,
}

pub type Intercept = fn(&mut Message);

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Sending messages",
    find: |discord| send::find(discord.index),
    replacement: &[function(|&at| at, &PARSE, parse_detour)],
    ..Patch::BASE
};

/// Whether outgoing message interception is active on this build.
pub fn ready() -> bool {
    PARSE.get().is_some()
}

/// Registers `intercept` to inspect or rewrite outgoing messages before Discord
/// creates the optimistic local message or queues the HTTP send.
///
/// Runs on Discord's Tokio runtime thread, not the GPUI UI thread.
pub fn intercept(intercept: Intercept) {
    INTERCEPTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(intercept);
}

fn keep(text: String) -> (*const u8, usize) {
    let boxed: Box<str> = text.into_boxed_str();
    let ptr = boxed.as_ptr();
    let len = boxed.len();
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() >= KEEP {
        kept.pop_front();
    }
    kept.push_back(boxed);
    (ptr, len)
}

fn run_intercepts(intercepts: &[Intercept], content: &str, flags: u64) -> Option<Message> {
    let mut message = Message {
        content: content.to_owned(),
        flags,
    };
    for &intercept in intercepts {
        if catch_unwind(AssertUnwindSafe(|| intercept(&mut message))).is_err() {
            guard::panicked(Part::Send, "outgoing message intercept");
        }
    }
    (message.content != content || message.flags != flags).then_some(message)
}

unsafe extern "C" fn parse_detour(out: *mut Parsed, ptr: *const u8, len: usize) -> *mut Parsed {
    let result = unsafe { PARSE.wait()(out, ptr, len) };
    if out.is_null() || !guard::allowed(Part::Send) {
        return result;
    }
    let intercepts = INTERCEPTS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if intercepts.is_empty() {
        return result;
    }
    let parsed = unsafe { &mut *out };
    let slice = if parsed.len == 0 {
        ""
    } else if parsed.ptr.is_null() {
        return result;
    } else {
        let bytes = unsafe { std::slice::from_raw_parts(parsed.ptr, parsed.len) };
        let Ok(text) = std::str::from_utf8(bytes) else {
            return result;
        };
        text
    };
    let original_flags = parsed.flags;
    let Some(changed) = run_intercepts(&intercepts, slice, original_flags) else {
        return result;
    };
    guard::acting(Part::Send);
    if changed.content != slice {
        let (new_ptr, new_len) = keep(changed.content);
        parsed.ptr = new_ptr;
        parsed.len = new_len;
    }
    parsed.flags = changed.flags;
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intercepts_chain_content_and_flags() {
        let append: Intercept = |msg| msg.content.push_str(" world");
        let silence: Intercept = |msg| msg.flags |= SUPPRESS_NOTIFICATIONS;
        let changed = run_intercepts(&[append, silence], "hello", 0).unwrap();
        assert_eq!(changed.content, "hello world");
        assert_eq!(changed.flags, SUPPRESS_NOTIFICATIONS);
        assert_eq!(run_intercepts(&[|_| {}], "hello", 0), None);
    }

    #[test]
    fn keep_retains_valid_memory_and_caps_buffer_size() {
        let mut ptrs = Vec::new();
        for i in 0..KEEP + 10 {
            let text = format!("message-{i}");
            let (ptr, len) = keep(text.clone());
            ptrs.push((ptr, len, text));
        }
        let kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(kept.len(), KEEP);
        // The most recent entry's pointer still reads the exact string.
        let (ptr, len, expected) = ptrs.last().unwrap();
        let bytes = unsafe { std::slice::from_raw_parts(*ptr, *len) };
        assert_eq!(std::str::from_utf8(bytes).unwrap(), expected);
    }
}
