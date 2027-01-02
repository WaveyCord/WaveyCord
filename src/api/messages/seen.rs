//! The messages that were lately drawn.
use super::{
    FOUND,
    redraws::{ViewId, current_view},
    types::Message,
};
use crate::engine::find::message::{COUNTED, Messages};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
};

pub(super) type SerializeFn = unsafe extern "C" fn(*const u8, *mut *mut RawVec) -> *mut c_void;

/// Discord's own `Vec`, as this build lays it out.
#[repr(C)]
pub(super) struct RawVec {
    pub(in crate::api) cap: usize,
    pub(in crate::api) ptr: *mut u8,
    pub(in crate::api) len: usize,
}

pub(super) const MAX_SEEN: usize = 512;

/// The message `id`, if a row lately drew it.
pub fn get(id: u64) -> Option<Rc<Message>> {
    SEEN.with_borrow(|seen| seen.get(&id)?.message.clone())
}

/// The id of a message that an element holds as an `Arc`.
///
/// # Safety
/// `shared` is null or such an `Arc`.
pub(in crate::api) unsafe fn shared_id(shared: *const c_void) -> Option<u64> {
    let found = FOUND.get().filter(|_| !shared.is_null())?;
    Some(unsafe { shared.byte_add(COUNTED + found.id).cast::<u64>().read() })
}

/// The view that lately drew the message `id`.
pub(in crate::api) fn view(id: u64) -> Option<ViewId> {
    SEEN.with_borrow(|seen| seen.get(&id)?.view)
}

/// The message whose row is being built, with all of it.
pub(in crate::api) fn drawing() -> Option<Rc<Message>> {
    DRAWING.with_borrow(Clone::clone)
}

/// The message whose row is being built.
pub(crate) fn building() -> Option<u64> {
    ROW_OF.get()
}

/// A message as last read, and the version of it that was read.
pub(super) struct Seen {
    pub(in crate::api) version: (usize, [usize; 4]),
    pub(in crate::api) message: Option<Rc<Message>>,
    /// The view that drew it.
    pub(in crate::api) view: Option<ViewId>,
    /// Monotonic counter of the last render that touched this entry.
    tick: u64,
}

thread_local! {
    pub(super) static SEEN: RefCell<HashMap<u64, Seen>> = RefCell::default();
    static TICK: Cell<u64> = const { Cell::new(0) };
    /// The message whose row is being built.
    pub(super) static ROW_OF: Cell<Option<u64>> = const { Cell::new(None) };
    pub(super) static DRAWING: RefCell<Option<Rc<Message>>> = const { RefCell::new(None) };
    /// The press of the button being built.
    pub(super) static BUILDING: Cell<Option<u64>> = const { Cell::new(None) };
    /// What each press stands for: a message and a button's id.
    pub(super) static PRESSES: RefCell<Vec<(u64, &'static str)>> = const { RefCell::new(Vec::new()) };
    /// Discord's allocator grows this and it is reused, never freed.
    pub(super) static JSON: RefCell<RawVec> = const {
        RefCell::new(RawVec { cap: 0, ptr: std::ptr::dangling_mut(), len: 0 })
    };
}

/// The message `row` is about to draw, and the length of its components.
pub(super) unsafe fn read_row(
    row: *const u8,
    window: *const u8,
) -> Option<(Rc<Message>, *mut usize)> {
    let found = FOUND.get()?;
    let shared = unsafe { row.add(found.shared).cast::<*mut u8>().read_unaligned() };
    if shared.is_null() {
        return None;
    }
    let message = unsafe { shared.add(COUNTED) };
    let id = unsafe { message.add(found.id).cast::<u64>().read() };
    // An edit or a late embed usually moves the message, and changes these.
    let lengths = found
        .media
        .map(|field| unsafe { &raw mut (*message.add(field).cast::<RawVec>()).len });
    let counts = lengths.map(|length| unsafe { length.read() });
    let version = (message.addr(), counts);
    let tick = TICK.with(|cell| {
        let next = cell.get().wrapping_add(1);
        cell.set(next);
        next
    });
    SEEN.with_borrow_mut(|seen| {
        if seen.len() >= MAX_SEEN && !seen.contains_key(&id) {
            evict_oldest(seen, MAX_SEEN / 2);
        }
        let entry = seen.entry(id).or_insert_with(|| Seen {
            version: (0, [0; 4]),
            message: None,
            view: None,
            tick,
        });
        entry.tick = tick;
        entry.view = unsafe { current_view(window) };
        if entry.version != version {
            entry.message = unsafe { json(found, message) }
                .and_then(|json| serde_json::from_slice::<serde_json::Value>(&json).ok())
                .filter(|json| json["id"].as_str() == Some(id.to_string().as_str()))
                .map(|json| Rc::new(Message { id, json }));
            entry.version = version;
        }
        Some((entry.message.clone()?, lengths[3]))
    })
}

/// Drops the oldest entries until at most `keep` remain, leaving visible rows cached.
fn evict_oldest(seen: &mut HashMap<u64, Seen>, keep: usize) {
    if seen.len() <= keep {
        return;
    }
    let mut ticks: Vec<u64> = seen.values().map(|entry| entry.tick).collect();
    let split = ticks.len() - keep;
    let (_, cutoff, _) = ticks.select_nth_unstable(split);
    let cutoff = *cutoff;
    seen.retain(|_, entry| entry.tick >= cutoff);
}

/// The message as Discord's own serializer writes it.
pub(super) unsafe fn json(found: &Messages, message: *const u8) -> Option<Vec<u8>> {
    JSON.with_borrow_mut(|buffer| {
        buffer.len = 0;
        let mut serializer = &raw mut *buffer;
        // SAFETY: `message` is live, and the serializer is a `&mut Vec<u8>`
        // that only Discord's allocator has grown.
        unsafe {
            let error = crate::engine::patch::fn_at::<SerializeFn>(found.serialize)(
                message,
                &raw mut serializer,
            );
            (error.is_null() && buffer.len <= buffer.cap)
                .then(|| std::slice::from_raw_parts(buffer.ptr, buffer.len).to_vec())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evict_oldest_keeps_recent_entries() {
        let mut seen = HashMap::new();
        for tick in 1..=10_u64 {
            seen.insert(
                tick,
                Seen {
                    version: (0, [0; 4]),
                    message: None,
                    view: None,
                    tick,
                },
            );
        }
        evict_oldest(&mut seen, 4);
        assert_eq!(seen.len(), 4);
        assert!((7..=10).all(|id| seen.contains_key(&id)));
    }
}
