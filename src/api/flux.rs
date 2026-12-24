//! Discord's gateway events, like `MESSAGE_CREATE`: what the Flux dispatcher
//! carried in the old client.
//!
//! [`dispatch`] hands the client an event as if its gateway had sent it, so all of
//! the client takes part. [`intercept`] stands between the client and what
//! listens to events: notifications, sounds and other features. The stores have
//! read an event by then, so dropping one does not undo it there. Bindings
//! adapted from Sunbird (EUPL-1.2); see THIRD_PARTY.md.
use super::http::raw::{INSTALLED, RawVec};
use phoenix_hook::image::Image;
use phoenix_sigs::{
    index::Index,
    locate::gateway::{
        DispatchObservers, GatewayRecv, ON_DISPATCH_SLOT, WS_MESSAGE_TEXT_TAG, dispatch_observers,
        recv,
    },
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    ffi::c_void,
    rc::Rc,
    sync::{Mutex, OnceLock, PoisonError, RwLock},
    task::Waker,
    time::{Duration, Instant},
};

/// One gateway event.
pub struct Event<'a> {
    /// Its name, like `MESSAGE_CREATE`.
    pub name: &'a str,
    data: &'a [u8],
}

impl Event<'_> {
    /// Its data. Some events are large, so look at the name first.
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(self.data).ok()
    }
}

/// What becomes of an event.
#[derive(Clone)]
pub enum Action {
    Pass,
    /// Nothing that listens hears of it.
    Drop,
    /// It goes on with other data.
    Replace(serde_json::Value),
}

pub type Intercept = fn(&Event<'_>) -> Action;

/// `register(client, observer, vtable)` of an `Arc<dyn DispatchObserver>`.
type RegisterFn = unsafe extern "C" fn(*const c_void, *const u8, *const usize);
/// `on_dispatch(self, name, data, store, effects)`, slices as pointer and length.
type OnDispatchFn = unsafe extern "C" fn(
    *const u8,
    *const u8,
    usize,
    *const u8,
    usize,
    *const c_void,
    *const c_void,
    usize,
);
/// `poll_next(out, self, &mut Context) -> out`.
type PollFn = unsafe extern "C" fn(*mut Frame, *mut c_void, *mut c_void) -> *mut Frame;

/// A `WsMessage`, or the `Poll` of one.
#[repr(C)]
struct Frame {
    tag: u64,
    payload: RawVec,
}

pub struct Found {
    observers: DispatchObservers,
    streams: GatewayRecv,
}

/// Words of an observer's method table that are kept, more than it has.
const TABLE: usize = 16;
const WORD: usize = size_of::<usize>();
/// Heartbeats wake an open gateway well within this.
const IDLE: Duration = Duration::from_secs(120);
/// How long a dispatched event waits for a gateway to take it.
const PATIENCE: Duration = Duration::from_secs(10);

/// An open gateway connection. A client has one for each account.
struct Stream {
    at: usize,
    polled: Instant,
    waker: Waker,
    /// Whether it was just given an event of ours, and is due one of its own.
    fed: bool,
}

/// An event of ours, and the connections still to be given it.
struct Waiting {
    frame: String,
    expires: Instant,
    streams: Vec<usize>,
}

#[derive(Default)]
struct Gateway {
    streams: Vec<Stream>,
    waiting: VecDeque<Waiting>,
}

#[derive(Default)]
struct Observers {
    /// Each method table Discord registered with, and our copy.
    tables: Vec<(usize, &'static [usize; TABLE])>,
    /// Each observer, and its own `on_dispatch`.
    observers: Vec<(usize, OnDispatchFn)>,
}

/// What was decided on the event its observers are being told of.
struct Round {
    event: (usize, usize, usize),
    told: Vec<usize>,
    /// `None` to pass it on, empty data to drop it.
    outcome: Rc<Outcome>,
}

enum Outcome {
    Pass,
    Drop,
    Replace(Vec<u8>),
}

static INTERCEPTS: RwLock<Vec<Intercept>> = RwLock::new(Vec::new());
static REGISTER: OnceLock<RegisterFn> = OnceLock::new();
static SEGMENTS: OnceLock<Vec<(usize, usize)>> = OnceLock::new();
static OBSERVERS: RwLock<Observers> = RwLock::new(Observers {
    tables: Vec::new(),
    observers: Vec::new(),
});
static POLLS: [OnceLock<PollFn>; 2] = [const { OnceLock::new() }; 2];
static GATEWAY: Mutex<Gateway> = Mutex::new(Gateway {
    streams: Vec::new(),
    waiting: VecDeque::new(),
});

thread_local! {
    static ROUND: RefCell<Option<Round>> = const { RefCell::new(None) };
}

/// Has `intercept` decide on every event before anything that listens hears of
/// it. The first that does not let it pass wins. It runs on a thread of the
/// client's, so it must be quick.
pub fn intercept(intercept: Intercept) {
    INTERCEPTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(intercept);
}

/// Gives the client the event `name` with `data`, as if from its gateway. Every
/// signed-in account gets it. Nothing is sent to Discord.
pub fn dispatch(name: &str, data: &serde_json::Value) -> Result<(), String> {
    if POLLS[0].get().is_none() {
        return Err("events cannot be dispatched on this build".into());
    }
    // Without a sequence number, heartbeats and resumes keep Discord's.
    let frame = serde_json::json!({ "op": 0, "s": null, "t": name, "d": data }).to_string();
    let wakers = {
        let mut gateway = GATEWAY.lock().unwrap_or_else(PoisonError::into_inner);
        gateway
            .streams
            .retain(|stream| stream.polled.elapsed() < IDLE);
        if gateway.streams.is_empty() {
            return Err("not connected".into());
        }
        let streams = gateway.streams.iter().map(|stream| stream.at).collect();
        gateway.waiting.push_back(Waiting {
            frame,
            expires: Instant::now() + PATIENCE,
            streams,
        });
        gateway
            .streams
            .iter()
            .map(|stream| stream.waker.clone())
            .collect::<Vec<_>>()
    };
    wakers.into_iter().for_each(Waker::wake);
    Ok(())
}

pub(super) fn locate(index: &Index<'_>) -> Result<Found, String> {
    let streams = recv(index)?;
    if streams.streams.is_empty() || streams.streams.len() > POLLS.len() {
        return Err(format!(
            "{} kinds of gateway streams",
            streams.streams.len()
        ));
    }
    Ok(Found {
        observers: dispatch_observers(index)?,
        streams,
    })
}

/// Needs Discord's allocator, which the HTTP API finds.
pub(super) fn install(image: &'static Image<'static>, found: Found) -> Result<(), String> {
    if INSTALLED.get().is_none() {
        return Err("Discord's allocator was not found".into());
    }
    let _ = SEGMENTS.set(
        image
            .segments
            .iter()
            .map(|segment| (segment.addr, segment.addr + segment.bytes.len()))
            .collect(),
    );
    let detours = [poll_detour::<0> as PollFn, poll_detour::<1>];
    let mut writes = Vec::new();
    // SAFETY: Discord's threads have not started. The locators found each
    // function and table slot by how Discord uses it.
    unsafe {
        let original = image
            .hook_entry(
                found.observers.register,
                register_detour as *const () as usize,
            )
            .map_err(|error| error.to_string())?;
        let _ = REGISTER.set(std::mem::transmute::<usize, RegisterFn>(original));
        for ((stream, detour), slot) in found.streams.streams.iter().zip(detours).zip(&POLLS) {
            let _ = slot.set(std::mem::transmute::<usize, PollFn>(stream.poll_next));
            writes.extend(stream.slots.iter().map(|&at| (at, detour as usize)));
        }
        image
            .swap_words(&writes)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Registers an observer with a copy of its method table that goes through us.
unsafe extern "C" fn register_detour(
    client: *const c_void,
    observer: *const u8,
    table: *const usize,
) {
    let ours = std::panic::catch_unwind(|| unsafe { wrap(observer, table) });
    let ours = ours.ok().flatten().unwrap_or(table);
    unsafe { REGISTER.wait()(client, observer, ours) }
}

unsafe fn wrap(observer: *const u8, table: *const usize) -> Option<*const usize> {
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
            std::mem::transmute::<usize, OnDispatchFn>(on_dispatch),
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
unsafe extern "C" fn dispatch_detour(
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
fn decide(observer: usize, name: &[u8], data: &[u8]) -> Rc<Outcome> {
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

/// Gives a connection an event of ours when one waits, else what it received.
unsafe extern "C" fn poll_detour<const KIND: usize>(
    out: *mut Frame,
    this: *mut c_void,
    cx: *mut c_void,
) -> *mut Frame {
    let fed = std::panic::catch_unwind(|| unsafe {
        // SAFETY: a `Context` opens with its waker's address.
        let waker = &**cx.cast::<*const Waker>();
        let frame = next(this.addr(), waker)?;
        write(out, frame.as_bytes())
    });
    if fed.ok().flatten().is_some() {
        return out;
    }
    unsafe { POLLS[KIND].wait()(out, this, cx) }
}

/// The event waiting for connection `at`. It gets one of its own in between.
fn next(at: usize, waker: &Waker) -> Option<String> {
    let mut gateway = GATEWAY.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    let Gateway { streams, waiting } = &mut *gateway;
    if !streams.iter().any(|stream| stream.at == at) {
        streams.retain(|stream| stream.polled.elapsed() < IDLE);
        streams.push(Stream {
            at,
            polled: now,
            waker: waker.clone(),
            fed: false,
        });
    }
    let stream = streams.iter_mut().find(|stream| stream.at == at)?;
    stream.polled = now;
    stream.waker.clone_from(waker);
    waiting.retain(|waiting| now < waiting.expires && !waiting.streams.is_empty());
    let next = waiting
        .iter_mut()
        .find(|waiting| waiting.streams.contains(&at));
    if std::mem::take(&mut stream.fed) {
        if next.is_some() {
            waker.wake_by_ref();
        }
        return None;
    }
    let next = next?;
    next.streams.retain(|stream| *stream != at);
    stream.fed = true;
    Some(next.frame.clone())
}

/// Writes a text frame to `out`, in memory Discord frees itself.
unsafe fn write(out: *mut Frame, text: &[u8]) -> Option<()> {
    let installed = INSTALLED.get()?;
    // SAFETY: a fresh buffer of Discord's own allocator, and the caller's slot
    // for a `Poll<Option<WsMessage>>`, which a ready text frame shares its
    // layout with.
    unsafe {
        let ptr = (installed.host_alloc)(text.len(), 1);
        if ptr.is_null() {
            return None;
        }
        ptr.copy_from_nonoverlapping(text.as_ptr(), text.len());
        out.write(Frame {
            tag: WS_MESSAGE_TEXT_TAG,
            payload: RawVec {
                cap: text.len(),
                ptr,
                len: text.len(),
            },
        });
    }
    Some(())
}
