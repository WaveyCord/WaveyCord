//! Gives events to Discord's own dispatcher, which has the stores read them and then tells
//! what listens.
use crate::engine::find::gateway::DISPATCHED;
use std::{
    sync::{
        LazyLock, Mutex, OnceLock, PoisonError,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Sender},
    },
    thread,
};

/// `dispatch(out, &client, &event, false) -> out`.
pub(super) type DispatchFn =
    unsafe extern "C" fn(*mut Outcome, *const usize, *const Named, bool) -> *mut Outcome;

/// What became of an event: a tag, then an error unless it is [`DISPATCHED`]. Larger than
/// what Discord writes.
#[repr(C, align(16))]
pub(super) struct Outcome {
    tag: i32,
    error: [u8; 252],
}

/// An event's name and its data as JSON, each a `&str`.
#[repr(C)]
pub(super) struct Named {
    name: (*const u8, usize),
    data: (*const u8, usize),
}

pub(super) static DISPATCH: OnceLock<DispatchFn> = OnceLock::new();

/// The client of each account that signed in.
static CLIENTS: Mutex<Vec<Weak>> = Mutex::new(Vec::new());

/// Where a client's `Arc` points, without keeping it alive: only its memory stays.
struct Weak(usize);

/// The two counts that start what an `Arc` points to.
#[repr(C)]
struct Counts {
    strong: AtomicUsize,
    weak: AtomicUsize,
}

impl Weak {
    fn counts(&self) -> &'static Counts {
        // SAFETY: our weak count, which is never given back, keeps the memory.
        unsafe { &*std::ptr::with_exposed_provenance(self.0) }
    }

    /// Runs `with` on the client unless it is gone, which it cannot be meanwhile.
    fn with(&self, with: impl FnOnce(*const usize)) -> bool {
        let strong = &self.counts().strong;
        let more = |count: usize| (count > 0).then(|| count + 1);
        let held = strong.try_update(Ordering::Acquire, Ordering::Relaxed, more);
        if held.is_err() {
            return false;
        }
        with(&raw const self.0);
        // The last one would have to drop the client, which is Discord's to do. It is kept
        // then, which takes signing out right while an event of ours is handled.
        let less = |count: usize| (count > 1).then(|| count - 1);
        let _ = strong.try_update(Ordering::Release, Ordering::Relaxed, less);
        true
    }
}

/// Notes a client, for events to be given to it.
///
/// # Safety
/// `client` is a live `&Arc`.
pub(super) unsafe fn note(client: *const usize) {
    if client.is_null() {
        return;
    }
    let client = Weak(unsafe { client.read() });
    let mut clients = CLIENTS.lock().unwrap_or_else(PoisonError::into_inner);
    if clients.iter().all(|known| known.0 != client.0) {
        client.counts().weak.fetch_add(1, Ordering::Relaxed);
        clients.push(client);
    }
}

type Event = (String, String);

/// Events are handled on a thread of ours, one after another. A plugin may dispatch one
/// from within another, while Discord still has its stores locked.
static EVENTS: LazyLock<Option<Sender<Event>>> = LazyLock::new(|| {
    let (events, waiting) = mpsc::channel::<Event>();
    let run = move || waiting.iter().for_each(|(name, data)| run(&name, &data));
    let thread = thread::Builder::new().name("waveycord-dispatch".into());
    thread.spawn(run).ok().map(|_| events)
});

/// Has Discord dispatch the event `name` with `data`, in every account that is signed in.
/// Nothing is sent to its servers.
pub fn dispatch(name: &str, data: &serde_json::Value) -> Result<(), String> {
    if DISPATCH.get().is_none() {
        return Err("events cannot be dispatched on this build".into());
    }
    let clients = CLIENTS.lock().unwrap_or_else(PoisonError::into_inner);
    let live = |client: &Weak| client.counts().strong.load(Ordering::Relaxed) > 0;
    if !clients.iter().any(live) {
        return Err("no account is signed in".into());
    }
    drop(clients);
    let events = EVENTS.as_ref().ok_or("no thread for events")?;
    let event = (name.to_owned(), data.to_string());
    events
        .send(event)
        .map_err(|_| "the thread for events is gone".into())
}

fn run(name: &str, data: &str) {
    // Drop the lock before dispatching so callbacks re-entering dispatch cannot deadlock.
    let clients = CLIENTS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .map(|client| Weak(client.0))
        .collect::<Vec<_>>();
    let event = Named {
        name: (name.as_ptr(), name.len()),
        data: (data.as_ptr(), data.len()),
    };
    for client in clients {
        client.with(|client| {
            let mut outcome = Outcome {
                tag: 0,
                error: [0; 252],
            };
            // SAFETY: what Discord calls it with. Both strings outlive the call.
            unsafe { DISPATCH.wait()(&mut outcome, client, &event, false) };
            if outcome.tag != DISPATCHED {
                crate::log::line(format_args!("Discord did not take our {name}."));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    static UNLOCKED: AtomicBool = AtomicBool::new(false);

    unsafe extern "C" fn check_unlocked(
        out: *mut Outcome,
        _client: *const usize,
        _event: *const Named,
        _batch: bool,
    ) -> *mut Outcome {
        UNLOCKED.store(CLIENTS.try_lock().is_ok(), Ordering::SeqCst);
        unsafe { (*out).tag = DISPATCHED };
        out
    }

    #[test]
    fn clients_lock_is_released_before_dispatching() {
        let _ = DISPATCH.set(check_unlocked);
        let counts = Box::leak(Box::new(Counts {
            strong: AtomicUsize::new(2),
            weak: AtomicUsize::new(1),
        }));
        let ptr = (&raw const *counts).expose_provenance();
        unsafe { note(&raw const ptr) };
        run("MESSAGE_UPDATE", "{}");
        assert!(UNLOCKED.load(Ordering::SeqCst));
    }
}
