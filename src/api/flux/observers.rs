//! Stands between the client and what listens to events.
use super::{
    INTERCEPTS,
    event::{Action, Event},
};
use crate::engine::find::gateway::ON_DISPATCH_SLOT;
use std::{
    cell::RefCell,
    ffi::c_void,
    rc::Rc,
    sync::{OnceLock, PoisonError, RwLock},
};

/// `register(client, observer, vtable)` of an `Arc<dyn DispatchObserver>`.
pub(super) type RegisterFn = unsafe extern "C" fn(*const c_void, *const u8, *const usize);

/// `on_dispatch(self, name, data, store, effects)`, slices as pointer and length.
pub(super) type OnDispatchFn = unsafe extern "C" fn(
    *const u8,
    *const u8,
    usize,
    *const u8,
    usize,
    *const c_void,
    *const c_void,
    usize,
);

/// Words of an observer's method table that are kept, more than it has.
pub(super) const TABLE: usize = 16;

pub(super) const WORD: usize = size_of::<usize>();

#[derive(Default)]
pub(super) struct Observers {
    /// Each method table Discord registered with, and our copy.
    pub(in crate::api) tables: Vec<(usize, &'static [usize; TABLE])>,
    /// Each observer, and its own `on_dispatch`.
    pub(in crate::api) observers: Vec<(usize, OnDispatchFn)>,
}

/// What was decided on the event its observers are being told of.
pub(super) struct Round {
    pub(in crate::api) event: (usize, usize, usize),
    pub(in crate::api) told: Vec<usize>,
    /// `None` to pass it on, empty data to drop it.
    pub(in crate::api) outcome: Rc<Outcome>,
}

pub(super) enum Outcome {
    Pass,
    Drop,
    Replace(Vec<u8>),
}

pub(super) static REGISTER: OnceLock<RegisterFn> = OnceLock::new();

pub(super) static SEGMENTS: OnceLock<Vec<(usize, usize)>> = OnceLock::new();

pub(super) static OBSERVERS: RwLock<Observers> = RwLock::new(Observers {
    tables: Vec::new(),
    observers: Vec::new(),
});

thread_local! {
    pub(super) static ROUND: RefCell<Option<Round>> = const { RefCell::new(None) };
}

/// Registers an observer with a copy of its method table that goes through us.
pub(super) unsafe extern "C" fn register_detour(
    client: *const c_void,
    observer: *const u8,
    table: *const usize,
) {
    let ours = std::panic::catch_unwind(|| unsafe {
        super::dispatch::note(client.cast());
        wrap(observer, table)
    });
    let ours = ours.ok().flatten().unwrap_or(table);
    unsafe { REGISTER.wait()(client, observer, ours) }
}

pub(super) unsafe fn wrap(observer: *const u8, table: *const usize) -> Option<*const usize> {
    let at = table.addr();
    let (_, end) = *SEGMENTS
        .get()?
        .iter()
        .find(|(start, end)| (*start..*end).contains(&at))?;
    let words = ((end - at) / WORD).min(TABLE);
    if words <= ON_DISPATCH_SLOT / WORD {
        return None;
    }
    // SAFETY: the table and its words lie in one mapped segment, and the slot
    // holds the observer's `on_dispatch`.
    let (original, on_dispatch) = unsafe {
        let original = std::slice::from_raw_parts(table, words);
        let on_dispatch = original[ON_DISPATCH_SLOT / WORD];
        (
            original,
            crate::engine::patch::fn_at::<OnDispatchFn>(on_dispatch),
        )
    };
    // The value lies past the `Arc`'s two counts, at its alignment.
    let this = observer.addr() + (2 * WORD).next_multiple_of(original[2].max(1));
    let mut observers = OBSERVERS.write().unwrap_or_else(PoisonError::into_inner);
    let known = observers.tables.iter().find(|(from, _)| *from == at);
    let copy = known.map(|(_, copy)| *copy).unwrap_or_else(|| {
        let mut copy = [0; TABLE];
        copy[..words].copy_from_slice(original);
        copy[ON_DISPATCH_SLOT / WORD] = dispatch_detour as *const () as usize;
        let copy = &*Box::leak(Box::new(copy));
        observers.tables.push((at, copy));
        copy
    });
    observers.observers.retain(|(known, _)| *known != this);
    observers.observers.push((this, on_dispatch));
    Some(copy.as_ptr())
}

#[allow(clippy::too_many_arguments)]
pub(super) unsafe extern "C" fn dispatch_detour(
    this: *const u8,
    name: *const u8,
    name_len: usize,
    data: *const u8,
    data_len: usize,
    store: *const c_void,
    effects: *const c_void,
    effects_len: usize,
) {
    let original = OBSERVERS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .observers
        .iter()
        .find(|(observer, _)| *observer == this.addr())
        .map(|(_, original)| *original);
    let Some(original) = original else {
        return;
    };
    let outcome = std::panic::catch_unwind(|| unsafe {
        let name = std::slice::from_raw_parts(name, name_len);
        let data = std::slice::from_raw_parts(data, data_len);
        decide(this.addr(), name, data)
    })
    .unwrap_or_else(|_| Rc::new(Outcome::Pass));
    let (data, data_len) = match &*outcome {
        Outcome::Pass => (data, data_len),
        Outcome::Drop => return,
        Outcome::Replace(data) => (data.as_ptr(), data.len()),
    };
    // SAFETY: Discord's own arguments, with data that `outcome` keeps alive.
    unsafe {
        original(
            this,
            name,
            name_len,
            data,
            data_len,
            store,
            effects,
            effects_len,
        );
    }
}

/// What to do with the event `observer` is being told of. Observers are told of an
/// event one after another, so plugins decide for the first and the rest follow.
pub(super) fn decide(observer: usize, name: &[u8], data: &[u8]) -> Rc<Outcome> {
    let intercepts = INTERCEPTS.read().unwrap_or_else(PoisonError::into_inner);
    if intercepts.is_empty() {
        return Rc::new(Outcome::Pass);
    }
    let event = (name.as_ptr().addr(), data.as_ptr().addr(), data.len());
    ROUND.with_borrow_mut(|round| {
        // An observer told twice means another event in the same memory.
        if let Some(round) = round
            && round.event == event
            && !round.told.contains(&observer)
        {
            round.told.push(observer);
            return round.outcome.clone();
        }
        let outcome = Rc::new(std::str::from_utf8(name).map_or(Outcome::Pass, |name| {
            let event = Event { name, data };
            intercepts
                .iter()
                .map(|intercept| intercept(&event))
                .find_map(|action| match action {
                    Action::Pass => None,
                    Action::Drop => Some(Outcome::Drop),
                    Action::Replace(data) => Some(Outcome::Replace(data.to_string().into_bytes())),
                })
                .unwrap_or(Outcome::Pass)
        }));
        *round = Some(Round {
            event,
            told: vec![observer],
            outcome: outcome.clone(),
        });
        outcome
    })
}
