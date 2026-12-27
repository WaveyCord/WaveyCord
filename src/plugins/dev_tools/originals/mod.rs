//! Keeps requests as they are, for the page to show: the recorder leaves out most headers and
//! much of the bodies. They are only in memory, and go once there are too many. What Discord
//! records itself, and exports, stays as clean as it is.
pub(super) mod secrets;
mod write;

use super::{
    find::{Record, record},
    patch::enabled,
};
use crate::{
    api::http::{self, memory::Headers},
    engine::patch::{Patch, call, function},
};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ffi::c_void,
    sync::{Arc, Mutex, OnceLock, PoisonError},
};
pub(super) use write::{curl, fetch};

type StartFn = unsafe extern "C" fn(*const c_void, *const u8, usize, *const u8, usize) -> *const u8;
type HeadersFn = unsafe extern "C" fn(*mut c_void, *const HeadersIter) -> *mut c_void;
type AnsweredFn = unsafe extern "C" fn(*const *const u8, u32, *const u8, usize, *mut c_void);
type CleanFn = unsafe extern "C" fn(*mut Cleaned, *mut c_void, *const u8, usize) -> *mut Cleaned;
type FinishFn =
    unsafe extern "C" fn(*const *const u8, *mut Cleaned, *mut Cleaned, usize, usize) -> usize;

/// What of an entry tells it from others.
#[repr(C)]
struct Numbered {
    number: u64,
    key: Key,
}

/// What goes through headers, up to where it says which.
#[repr(C)]
struct HeadersIter {
    at: [usize; 2],
    headers: *const Headers,
}

/// What the recorder makes of a body.
#[repr(C)]
struct Cleaned {
    /// The largest but one if there is none.
    kind: usize,
    rest: [usize; 8],
    /// How long the body was.
    size: usize,
}

const NO_BODY: usize = usize::MAX - 1;

static START: OnceLock<StartFn> = OnceLock::new();
static ASKED: OnceLock<HeadersFn> = OnceLock::new();
static KEPT_HEADERS: OnceLock<HeadersFn> = OnceLock::new();
static ANSWERED: OnceLock<AnsweredFn> = OnceLock::new();
static CLEAN: OnceLock<CleanFn> = OnceLock::new();
static FINISH: OnceLock<FinishFn> = OnceLock::new();
static PLACES: OnceLock<Record> = OnceLock::new();

pub(crate) static PATCH: Patch<Record> = Patch {
    name: "Requests as they are",
    find: |discord| record(discord.index),
    replacement: &[
        call(|found| found.start, &START, start_detour),
        call(|found| found.headers[0], &ASKED, asked_detour),
        call(|found| found.headers[1], &KEPT_HEADERS, answer_detour),
        call(|found| found.answered, &ANSWERED, answered_detour),
        function(|found| found.clean, &CLEAN, clean_detour),
        function(|found| found.finish, &FINISH, finish_detour),
    ],
    ready: |found| {
        let _ = PLACES.set(found);
        Ok(())
    },
    ..Patch::BASE
};

type List = Vec<(String, String)>;

/// When a request started, in milliseconds, and the number of its call.
#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct Key(pub(super) u64, pub(super) u64);

/// A request as it was sent, and what came back as it was.
#[derive(Clone, Default)]
pub(super) struct Original {
    pub(super) method: String,
    pub(super) address: String,
    pub(super) asked: List,
    pub(super) answered: List,
    pub(super) request: Option<Arc<str>>,
    pub(super) response: Option<Arc<str>>,
}

impl Original {
    fn size(&self) -> usize {
        let bodies = [&self.request, &self.response];
        bodies.into_iter().flatten().map(|body| body.len()).sum()
    }
}

#[derive(Default)]
struct Originals {
    /// The oldest first.
    all: BTreeMap<Key, Original>,
    size: usize,
}

static ORIGINALS: Mutex<Originals> = Mutex::new(Originals {
    all: BTreeMap::new(),
    size: 0,
});

impl Originals {
    fn change(&mut self, key: Key, change: impl FnOnce(&mut Original)) {
        /// As many as the page lists, and few enough bytes to not matter.
        const MOST: usize = 2000;
        const LARGEST: usize = 32 << 20;
        let one = self.all.entry(key).or_default();
        let before = one.size();
        change(one);
        self.size = self.size + one.size() - before;
        while self.all.len() > MOST || self.size > LARGEST {
            let Some((_, oldest)) = self.all.pop_first() else {
                break;
            };
            self.size -= oldest.size();
        }
    }
}

fn change(key: Key, change: impl FnOnce(&mut Original)) {
    ORIGINALS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .change(key, change);
}

/// The request that is known by `key`.
pub(super) fn get(key: Key) -> Option<Original> {
    let originals = ORIGINALS.lock().unwrap_or_else(PoisonError::into_inner);
    originals.all.get(&key).cloned()
}

/// The key of the request that `page` has selected.
///
/// # Safety
/// The page is live, and has one.
pub(super) unsafe fn selected(page: *const c_void) -> Option<Key> {
    let places = PLACES.get()?;
    // SAFETY: the selected one, which the page has a copy of.
    Some(unsafe { key(page.cast::<u8>().add(places.selected), places) })
}

/// # Safety
/// `entry` is a live one, with these places.
unsafe fn key(entry: *const u8, places: &Record) -> Key {
    // Its number comes later. What follows that is there from the start.
    unsafe { entry.add(places.number).cast::<Numbered>().read().key }
}

thread_local! {
    /// The request that is being sent, whose headers are next.
    static SENT: Cell<Option<Key>> = const { Cell::new(None) };
    /// The headers of an answer, until it is known whose.
    static HEADERS: RefCell<Option<List>> = const { RefCell::new(None) };
    /// The bodies that were cleaned, until it is known whose.
    static BODIES: RefCell<Vec<(usize, Option<Arc<str>>)>> = const { RefCell::new(Vec::new()) };
}

/// # Safety
/// `entry` is null or a live one of the recorder's.
unsafe fn known(entry: *const u8) -> Option<Key> {
    let places = PLACES.get().filter(|_| !entry.is_null())?;
    // These are written once, as the entry is made.
    Some(unsafe { key(entry.add(places.entry), places) })
}

unsafe extern "C" fn start_detour(
    ids: *const c_void,
    method: *const u8,
    method_length: usize,
    url: *const u8,
    length: usize,
) -> *const u8 {
    unsafe {
        let entry = START.wait()(ids, method, method_length, url, length);
        let key = known(entry).filter(|_| enabled());
        SENT.set(key);
        if let Some(key) = key {
            // SAFETY: Discord's own `&str`s.
            let text = |start, length| {
                String::from_utf8_lossy(std::slice::from_raw_parts(start, length)).into_owned()
            };
            let (method, url) = (text(method, method_length), text(url, length));
            change(key, |one| {
                one.method = method;
                // An overridden one is made to us instead.
                one.address = http::asked(&url).unwrap_or(url);
            });
        }
        entry
    }
}

/// # Safety
/// `iter` was just made, to go through live headers.
unsafe fn all(iter: *const HeadersIter) -> List {
    unsafe { (*(*iter).headers).list_all() }
}

unsafe extern "C" fn asked_detour(out: *mut c_void, iter: *const HeadersIter) -> *mut c_void {
    if let Some(key) = SENT.take() {
        let headers = unsafe { all(iter) };
        change(key, |one| one.asked = headers);
    }
    unsafe { ASKED.wait()(out, iter) }
}

unsafe extern "C" fn answer_detour(out: *mut c_void, iter: *const HeadersIter) -> *mut c_void {
    if enabled() {
        let headers = unsafe { all(iter) };
        HEADERS.set(Some(headers));
    }
    unsafe { KEPT_HEADERS.wait()(out, iter) }
}

unsafe extern "C" fn answered_detour(
    entry: *const *const u8,
    status: u32,
    reason: *const u8,
    length: usize,
    headers: *mut c_void,
) {
    if let Some(headers) = HEADERS.take()
        && let Some(key) = unsafe { known(*entry) }
    {
        change(key, |one| one.answered = headers);
    }
    unsafe { ANSWERED.wait()(entry, status, reason, length, headers) }
}

unsafe extern "C" fn clean_detour(
    out: *mut Cleaned,
    kind: *mut c_void,
    body: *const u8,
    length: usize,
) -> *mut Cleaned {
    /// More would take long to show.
    const LONGEST: usize = 4 << 20;
    if enabled() {
        let text = (1..=LONGEST).contains(&length).then(|| {
            // SAFETY: Discord's own bytes.
            let bytes = unsafe { std::slice::from_raw_parts(body, length) };
            std::str::from_utf8(bytes).ok().map(Arc::from)
        });
        BODIES.with_borrow_mut(|bodies| bodies.push((length, text.flatten())));
    }
    unsafe { CLEAN.wait()(out, kind, body, length) }
}

/// Both bodies were cleaned in this order just before, but for one that is not there, or that
/// nothing is known of but its length.
unsafe extern "C" fn finish_detour(
    entry: *const *const u8,
    request: *mut Cleaned,
    response: *mut Cleaned,
    more: usize,
    length: usize,
) -> usize {
    let bodies = BODIES.take();
    // SAFETY: what Discord files the bodies with.
    let key = unsafe { known(*entry) };
    if let Some(key) = key.filter(|_| !bodies.is_empty()) {
        let mut bodies = bodies.into_iter().peekable();
        let mut next = |cleaned: *mut Cleaned| {
            // SAFETY: one that was just made, or that says that it is none.
            let (kind, size) = unsafe { ((*cleaned).kind, (*cleaned).size) };
            if kind == NO_BODY {
                return None;
            }
            bodies.next_if(|(length, _)| *length == size)?.1
        };
        let (request, response) = (next(request), next(response));
        change(key, |one| {
            one.request = request;
            one.response = response;
        });
    }
    unsafe { FINISH.wait()(entry, request, response, more, length) }
}

#[cfg(test)]
mod tests {
    use super::{Key, Originals};

    #[test]
    fn the_oldest_go_first() {
        let mut originals = Originals::default();
        let body = || Some("x".repeat(12 << 20).into());
        for number in 0..4 {
            originals.change(Key(number, 0), |one| one.response = body());
        }
        assert_eq!(
            originals.all.keys().map(|key| key.0).collect::<Vec<_>>(),
            [2, 3]
        );
        assert_eq!(originals.size, 24 << 20);
    }
}
