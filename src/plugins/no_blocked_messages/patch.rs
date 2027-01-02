//! Hides blocked/ignored collapsed message rows and drops incoming messages when enabled.
use super::{
    find::{self, Held, Incoming, Toggle},
    settings::{SETTINGS, Settings},
};
use crate::{
    api::flux::{Action, Event},
    engine::patch::{Patch, call, function, keep},
    guard::{self, Part},
    ui::{self, AnyElement},
};
use serde::Deserialize;
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{Mutex, OnceLock, PoisonError},
    time::Instant,
};

/// Discord's collapsed group kinds for blocked and ignored authors.
pub(super) const KIND_BLOCKED: u8 = 1;
pub(super) const KIND_IGNORED: u8 = 2;

/// `Ok(())` tag returned by state-core gateway event handlers.
const DISPATCH_OK: u64 = -2_i64 as u64;

/// Collapsed group description returned by Discord's message grouping helper.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Group {
    pub(super) first_index: usize,
    pub(super) group_id: u64,
    pub(super) count: usize,
    pub(super) kind: u8,
}

/// Raw gateway event passed into state-core domain handlers.
#[repr(C)]
struct RawEvent {
    name: *const u8,
    name_len: usize,
    data: *const u8,
    data_len: usize,
}

type ToggleFn = unsafe extern "C" fn(
    *mut AnyElement,
    *const c_void,
    *const u8,
    u32,
    u32,
    *const c_void,
) -> *mut AnyElement;
type GroupFn =
    unsafe extern "C" fn(*mut Group, *const c_void, usize, usize, *const u64, usize) -> *mut Group;
type MessageCreateFn =
    unsafe extern "C" fn(*mut u64, *mut c_void, *const RawEvent, *mut c_void) -> *mut u64;
type RelationshipFn = unsafe extern "C" fn(*const c_void, u64) -> bool;

static TOGGLE_FN: OnceLock<ToggleFn> = OnceLock::new();
static KIND_AT: OnceLock<usize> = OnceLock::new();
static GROUP_FN: OnceLock<GroupFn> = OnceLock::new();
static MESSAGE_CREATE: OnceLock<MessageCreateFn> = OnceLock::new();
static IS_BLOCKED: OnceLock<RelationshipFn> = OnceLock::new();
static IS_IGNORED: OnceLock<RelationshipFn> = OnceLock::new();

/// Recently dropped incoming message IDs so dispatch observers also skip them.
static DROPPED: Mutex<Dropped> = Mutex::new(Dropped::new());

pub(super) struct Dropped {
    ids: [u64; 16],
    next: usize,
}

impl Dropped {
    pub(super) const fn new() -> Self {
        Self {
            ids: [0; 16],
            next: 0,
        }
    }

    pub(super) fn push(&mut self, id: u64) {
        if id == 0 {
            return;
        }
        self.ids[self.next] = id;
        self.next = (self.next + 1) % self.ids.len();
    }

    pub(super) fn take(&mut self, id: u64) -> bool {
        if id == 0 {
            return false;
        }
        for slot in &mut self.ids {
            if *slot == id {
                *slot = 0;
                return true;
            }
        }
        false
    }
}

pub fn ready() -> bool {
    TOGGLE_FN.get().is_some() || GROUP_FN.get().is_some()
}

pub(crate) static TOGGLE: Patch<Toggle> = Patch {
    name: "Blocked message toggles",
    find: |discord| find::toggle(discord.index),
    replacement: &[function(|found| found.render, &TOGGLE_FN, toggle_detour)],
    ready: |found| {
        let _ = KIND_AT.set(found.kind);
        Ok(())
    },
    ..Patch::BASE
};

pub(crate) static HELD: Patch<Held> = Patch {
    name: "Blocked messages",
    find: |discord| find::held(discord.index),
    replacement: &[
        call(|found| found.collapsed, &GROUP_FN, held_group_detour),
        call(|found| found.item, &GROUP_FN, held_group_detour),
    ],
    ..Patch::BASE
};

pub(crate) static INCOMING: Patch<Incoming> = Patch {
    name: "Incoming blocked messages",
    find: |discord| find::incoming(discord.index),
    replacement: &[
        function(
            |found| found.message_create,
            &MESSAGE_CREATE,
            message_create_detour,
        ),
        keep(|found| found.is_blocked, &IS_BLOCKED),
        keep(|found| found.is_ignored, &IS_IGNORED),
    ],
    ..Patch::BASE
};

pub(super) fn should_hide_kind(settings: &Settings, kind: u8) -> bool {
    settings.enabled
        && (kind == KIND_BLOCKED || (settings.apply_to_ignored_users && kind == KIND_IGNORED))
}

/// Marks a collapsed group as neither first nor expandable when its kind should be hidden,
/// keeping `kind` intact so both renderers skip the toggle and any unread/date divider.
pub(super) fn hide_group(settings: &Settings, group: &mut Group) -> bool {
    if !should_hide_kind(settings, group.kind) {
        return false;
    }
    group.first_index = usize::MAX;
    group.group_id = 0;
    true
}

/// Last hidden collapsed-group span on the render thread, avoiding O(N^2) scans
/// when a channel has many consecutive blocked/ignored messages.
#[derive(Clone, Copy)]
struct LastHidden {
    rows: usize,
    len: usize,
    boundaries: usize,
    boundaries_len: usize,
    first: usize,
    end: usize,
    kind: u8,
    first_row: usize,
}

thread_local! {
    static LAST_HIDDEN: Cell<Option<LastHidden>> = const { Cell::new(None) };
}

fn hide(group: &mut Group) -> bool {
    if group.kind != KIND_BLOCKED && group.kind != KIND_IGNORED {
        return false;
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        hide_group(&SETTINGS.get(), group)
    })) {
        Ok(hidden) => hidden,
        Err(_) => {
            guard::panicked(Part::Blocked, "settings lookup");
            false
        }
    }
}

fn hidden(kind: u8) -> bool {
    if kind != KIND_BLOCKED && kind != KIND_IGNORED {
        return false;
    }
    match std::panic::catch_unwind(|| should_hide_kind(&SETTINGS.get(), kind)) {
        Ok(hide) => hide,
        Err(_) => {
            guard::panicked(Part::Blocked, "settings lookup");
            false
        }
    }
}

unsafe extern "C" fn toggle_detour(
    out: *mut AnyElement,
    this: *const c_void,
    props: *const u8,
    a3: u32,
    a4: u32,
    a5: *const c_void,
) -> *mut AnyElement {
    if guard::allowed(Part::Blocked) && !out.is_null() && !props.is_null() {
        let started = Instant::now();
        let kind = unsafe { props.add(*KIND_AT.wait()).read() };
        if hidden(kind) {
            guard::acting(Part::Blocked);
            match std::panic::catch_unwind(ui::nothing) {
                Ok(Some(empty)) => {
                    unsafe { out.write(empty) };
                    guard::record_ui(Part::Blocked, started.elapsed());
                    return out;
                }
                Ok(None) => {}
                Err(_) => guard::panicked(Part::Blocked, "toggle hide"),
            }
        }
    }
    unsafe { TOGGLE_FN.wait()(out, this, props, a3, a4, a5) }
}

unsafe extern "C" fn held_group_detour(
    out: *mut Group,
    rows: *const c_void,
    len: usize,
    index: usize,
    boundaries: *const u64,
    boundaries_len: usize,
) -> *mut Group {
    if !guard::allowed(Part::Blocked) || out.is_null() {
        return unsafe { GROUP_FN.wait()(out, rows, len, index, boundaries, boundaries_len) };
    }
    let started = Instant::now();
    if !rows.is_null()
        && index < len
        && let Some(last) = LAST_HIDDEN.get()
        && last.rows == rows as usize
        && last.len == len
        && last.boundaries == boundaries as usize
        && last.boundaries_len == boundaries_len
        && index > last.first
        && index < last.end
        && unsafe { *rows.cast::<usize>().add(last.first) } == last.first_row
        && hidden(last.kind)
    {
        guard::acting(Part::Blocked);
        unsafe {
            out.write(Group {
                first_index: usize::MAX,
                group_id: 0,
                count: last.end - last.first,
                kind: last.kind,
            });
        }
        guard::record_ui(Part::Blocked, started.elapsed());
        return out;
    }
    let pre = started.elapsed();
    let result = unsafe { GROUP_FN.wait()(out, rows, len, index, boundaries, boundaries_len) };
    let post = Instant::now();
    let group = unsafe { &mut *out };
    let first = group.first_index;
    let count = group.count;
    if hide(group) {
        guard::acting(Part::Blocked);
        if !rows.is_null() && first < len && count > 1 {
            let end = first.saturating_add(count).min(len);
            let first_row = unsafe { *rows.cast::<usize>().add(first) };
            LAST_HIDDEN.set(Some(LastHidden {
                rows: rows as usize,
                len,
                boundaries: boundaries as usize,
                boundaries_len,
                first,
                end,
                kind: group.kind,
                first_row,
            }));
        }
        guard::record_ui(Part::Blocked, pre + post.elapsed());
    }
    result
}

#[derive(Deserialize)]
struct IncomingMessage<'a> {
    id: Option<&'a str>,
    author: Option<Author<'a>>,
}

#[derive(Deserialize)]
struct Author<'a> {
    id: Option<&'a str>,
}

/// Extracts `(message_id, author_id)` from a `MESSAGE_CREATE` JSON payload.
pub(super) fn extract_ids(data: &[u8]) -> Option<(u64, u64)> {
    let parsed: IncomingMessage<'_> = serde_json::from_slice(data).ok()?;
    let author = parsed.author?.id?.parse().ok()?;
    let message = parsed.id.and_then(|id| id.parse().ok()).unwrap_or(0);
    Some((message, author))
}

unsafe extern "C" fn message_create_detour(
    out: *mut u64,
    state: *mut c_void,
    event: *const RawEvent,
    effects: *mut c_void,
) -> *mut u64 {
    if !guard::allowed(Part::Blocked) || out.is_null() || event.is_null() {
        return unsafe { MESSAGE_CREATE.wait()(out, state, event, effects) };
    }
    let drop = match std::panic::catch_unwind(|| {
        let settings = SETTINGS.get();
        if !settings.enabled || !settings.ignore_messages {
            return false;
        }
        let data = unsafe {
            let raw = &*event;
            if raw.data.is_null() || raw.data_len == 0 {
                return false;
            }
            std::slice::from_raw_parts(raw.data, raw.data_len)
        };
        let Some((message_id, author_id)) = extract_ids(data) else {
            return false;
        };
        let blocked = unsafe { IS_BLOCKED.wait()(state, author_id) };
        let ignored =
            settings.apply_to_ignored_users && unsafe { IS_IGNORED.wait()(state, author_id) };
        if blocked || ignored {
            guard::acting(Part::Blocked);
            DROPPED
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(message_id);
            return true;
        }
        false
    }) {
        Ok(drop) => drop,
        Err(_) => {
            guard::panicked(Part::Blocked, "incoming message");
            false
        }
    };
    if drop {
        unsafe { out.write(DISPATCH_OK) };
        return out;
    }
    unsafe { MESSAGE_CREATE.wait()(out, state, event, effects) }
}

#[derive(Deserialize)]
struct MessageId {
    id: Option<String>,
}

/// Drops `MESSAGE_CREATE` before dispatch observers run if the store already ignored it.
pub(super) fn observe(event: &Event) -> Action {
    if event.name != "MESSAGE_CREATE" {
        return Action::Pass;
    }
    let settings = SETTINGS.get();
    if !settings.enabled || !settings.ignore_messages {
        return Action::Pass;
    }
    let Some(message_id) = event
        .read::<MessageId>()
        .and_then(|message| message.id?.parse().ok())
    else {
        return Action::Pass;
    };
    let dropped = DROPPED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take(message_id);
    if dropped { Action::Drop } else { Action::Pass }
}
