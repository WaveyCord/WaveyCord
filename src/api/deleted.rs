//! Keeps messages that were deleted in Discord's own store, so they stay where they are.
use super::flux::{self, Action};
use crate::engine::{
    find::deleted::{Deletes, READ},
    hook,
};
use std::{
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

/// Keeps some deleted messages, each by its channel and id. Both are called more than
/// once and on Discord's own threads, so they must be quick and agree with themselves.
#[derive(Clone, Copy)]
pub struct Keeper {
    /// Whether to keep the message if it is deleted, which it may never be.
    pub wants: fn(channel: u64, message: u64) -> bool,
    /// The message was deleted and kept.
    pub kept: fn(channel: u64, message: u64),
}

/// A `MESSAGE_DELETE` or `MESSAGE_DELETE_BULK` that was read.
#[repr(C)]
struct Deleted {
    kind: u64,
    channel: u64,
    /// A `Vec<u64>` of messages.
    capacity: usize,
    messages: *mut u64,
    count: usize,
}

/// How an `Option` of an edit opens without one.
const NO_EDIT: u64 = u64::MAX;

/// An `Option<u64>` as it is returned.
#[repr(C)]
struct Begun {
    some: u64,
    id: u64,
}

type ReadFn = unsafe extern "C" fn(*mut Deleted, *const c_void) -> *mut Deleted;

type BeginFn = unsafe extern "C" fn(*const c_void, u64, u64, *const u64) -> Begun;
type RemoveFn = unsafe extern "C" fn(*const c_void, u64, u64);

static READ_EVENT: OnceLock<ReadFn> = OnceLock::new();
static BEGIN: OnceLock<BeginFn> = OnceLock::new();
static REMOVE: OnceLock<RemoveFn> = OnceLock::new();
static KEEPERS: RwLock<Vec<Keeper>> = RwLock::new(Vec::new());

/// Has `keeper` decide on every message that is deleted.
pub fn keep(keeper: Keeper) {
    KEEPERS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(keeper);
}

pub fn ready() -> bool {
    REMOVE.get().is_some()
}

fn wanted(channel: u64, message: u64) -> bool {
    let keepers = KEEPERS.read().unwrap_or_else(PoisonError::into_inner);
    keepers
        .iter()
        .any(|keeper| (keeper.wants)(channel, message))
}

/// Whether the message, which is deleted now, is kept.
fn kept(channel: u64, message: u64) -> bool {
    let keepers = KEEPERS.read().unwrap_or_else(PoisonError::into_inner);
    let mut kept = false;
    for keeper in keepers.iter().filter(|it| (it.wants)(channel, message)) {
        (keeper.kept)(channel, message);
        kept = true;
    }
    kept
}

pub(super) fn install(found: Deletes) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and each detour has the signature of
    // what it takes the place of.
    unsafe {
        let original = hook::entry(found.read, read_detour as *const () as usize)?;
        let _ = READ_EVENT.set(std::mem::transmute::<usize, ReadFn>(original));
        let original = hook::entry(found.begin, begin_detour as *const () as usize)?;
        let _ = BEGIN.set(std::mem::transmute::<usize, BeginFn>(original));
        let original = hook::entry(found.remove, remove_detour as *const () as usize)?;
        let _ = REMOVE.set(std::mem::transmute::<usize, RemoveFn>(original));
    }
    // What listens hears nothing of a message that is still there.
    flux::intercept(|event| {
        let one = match event.name {
            "MESSAGE_DELETE" => event.json(),
            _ => None,
        };
        let id = |field: &str| one.as_ref()?[field].as_str()?.parse().ok();
        match (id("channel_id"), id("id")) {
            (Some(channel), Some(message)) if kept(channel, message) => Action::Drop,
            _ => Action::Pass,
        }
    });
    Ok(())
}

unsafe extern "C" fn read_detour(out: *mut Deleted, event: *const c_void) -> *mut Deleted {
    unsafe {
        let result = READ_EVENT.wait()(out, event);
        let deleted = &mut *out;
        if deleted.kind == READ && deleted.count > 0 {
            // SAFETY: the list that was just read, which is ours to shorten: numbers need
            // no dropping, and its capacity stays.
            let messages = std::slice::from_raw_parts_mut(deleted.messages, deleted.count);
            let channel = deleted.channel;
            let left = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                remaining(messages, |message| !kept(channel, message))
            }));
            deleted.count = left.unwrap_or(deleted.count);
        }
        result
    }
}

/// Discord removes a message it is asked to delete at once, and puts it back if the
/// server refuses. One to keep stays instead, as with that turned off.
unsafe extern "C" fn begin_detour(
    client: *const c_void,
    channel: u64,
    message: u64,
    edit: *const u64,
) -> Begun {
    // SAFETY: Discord's own arguments. No edit, which is a deletion, has nothing to drop.
    unsafe {
        let deletes = edit.read() == NO_EDIT;
        if deletes && std::panic::catch_unwind(|| wanted(channel, message)).unwrap_or(false) {
            return Begun { some: 0, id: 0 };
        }
        BEGIN.wait()(client, channel, message, edit)
    }
}

unsafe extern "C" fn remove_detour(client: *const c_void, channel: u64, message: u64) {
    if !std::panic::catch_unwind(|| kept(channel, message)).unwrap_or(false) {
        // SAFETY: Discord's own arguments.
        unsafe { REMOVE.wait()(client, channel, message) }
    }
}

/// Moves those of `messages` that pass to the front, in order, and counts them.
fn remaining(messages: &mut [u64], passes: impl Fn(u64) -> bool) -> usize {
    let mut left = 0;
    for at in 0..messages.len() {
        if passes(messages[at]) {
            messages.swap(left, at);
            left += 1;
        }
    }
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kept_messages_leave_the_list_and_the_rest_keep_their_order() {
        let mut messages = [1, 2, 3, 4, 5];
        let left = remaining(&mut messages, |message| message % 2 == 1);
        assert_eq!(messages[..left], [1, 3, 5]);
        assert_eq!(remaining(&mut messages, |_| false), 0);
        assert_eq!(remaining(&mut [], |_| true), 0);
    }
}
