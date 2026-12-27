//! Keeps track of the gateway's connections, whose thread is the one requests are made on.
use std::{
    ffi::c_void,
    sync::{Mutex, OnceLock, PoisonError},
    task::Waker,
    time::{Duration, Instant},
};

/// `poll_next(out, self, &mut Context) -> out`.
pub(super) type PollFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> *mut c_void;

/// Heartbeats wake an open gateway well within this.
const IDLE: Duration = Duration::from_secs(120);

/// An open gateway connection. A client has one for each account.
struct Stream {
    at: usize,
    polled: Instant,
    waker: Waker,
}

pub(super) static POLLS: [OnceLock<PollFn>; 2] = [const { OnceLock::new() }; 2];

static STREAMS: Mutex<Vec<Stream>> = Mutex::new(Vec::new());

/// Whether a gateway connection is open.
pub(in crate::api) fn connected() -> bool {
    let streams = STREAMS.lock().unwrap_or_else(PoisonError::into_inner);
    streams.iter().any(|stream| stream.polled.elapsed() < IDLE)
}

/// Has every gateway connection polled again soon.
pub(in crate::api) fn wake() {
    let streams = STREAMS.lock().unwrap_or_else(PoisonError::into_inner);
    let wakers = streams.iter().map(|stream| stream.waker.clone());
    let wakers = wakers.collect::<Vec<_>>();
    drop(streams);
    wakers.into_iter().for_each(Waker::wake);
}

pub(super) unsafe extern "C" fn poll_detour<const KIND: usize>(
    out: *mut c_void,
    this: *mut c_void,
    cx: *mut c_void,
) -> *mut c_void {
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: the gateway lives on the runtime Discord's requests run on, and a
        // `Context` opens with its waker's address.
        let waker = unsafe {
            crate::api::http::drive(cx);
            &**cx.cast::<*const Waker>()
        };
        note(this.addr(), waker);
    });
    unsafe { POLLS[KIND].wait()(out, this, cx) }
}

fn note(at: usize, waker: &Waker) {
    let mut streams = STREAMS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(stream) = streams.iter_mut().find(|stream| stream.at == at) {
        stream.polled = Instant::now();
        stream.waker.clone_from(waker);
        return;
    }
    streams.retain(|stream| stream.polled.elapsed() < IDLE);
    streams.push(Stream {
        at,
        polled: Instant::now(),
        waker: waker.clone(),
    });
}
