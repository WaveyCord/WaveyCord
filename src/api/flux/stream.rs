//! Hands the client events as if its gateway had sent them.
use crate::{
    api::http::memory::{Buffer, HEAP},
    engine::find::gateway::TEXT_TAG,
};
use std::{
    collections::VecDeque,
    ffi::c_void,
    sync::{Mutex, OnceLock, PoisonError},
    task::Waker,
    time::{Duration, Instant},
};

/// `poll_next(out, self, &mut Context) -> out`.
pub(super) type PollFn = unsafe extern "C" fn(*mut Frame, *mut c_void, *mut c_void) -> *mut Frame;

/// A `WsMessage`, or the `Poll` of one.
#[repr(C)]
pub(super) struct Frame {
    pub(in crate::api) tag: u64,
    pub(in crate::api) payload: Buffer,
}

/// Heartbeats wake an open gateway well within this.
pub(super) const IDLE: Duration = Duration::from_secs(120);

/// How long a dispatched event waits for a gateway to take it.
pub(super) const PATIENCE: Duration = Duration::from_secs(10);

/// An open gateway connection. A client has one for each account.
pub(super) struct Stream {
    pub(in crate::api) at: usize,
    pub(in crate::api) polled: Instant,
    pub(in crate::api) waker: Waker,
    /// Whether it was just given an event of ours, and is due one of its own.
    pub(in crate::api) fed: bool,
}

/// An event of ours, and the connections still to be given it.
pub(super) struct Waiting {
    pub(in crate::api) frame: String,
    pub(in crate::api) expires: Instant,
    pub(in crate::api) streams: Vec<usize>,
}

#[derive(Default)]
pub(super) struct Gateway {
    pub(in crate::api) streams: Vec<Stream>,
    pub(in crate::api) waiting: VecDeque<Waiting>,
}

pub(super) static POLLS: [OnceLock<PollFn>; 2] = [const { OnceLock::new() }; 2];

pub(super) static GATEWAY: Mutex<Gateway> = Mutex::new(Gateway {
    streams: Vec::new(),
    waiting: VecDeque::new(),
});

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

/// Gives a connection an event of ours when one waits, else what it received.
pub(super) unsafe extern "C" fn poll_detour<const KIND: usize>(
    out: *mut Frame,
    this: *mut c_void,
    cx: *mut c_void,
) -> *mut Frame {
    // SAFETY: the gateway lives on the runtime Discord's requests run on.
    let _ = std::panic::catch_unwind(|| unsafe { crate::api::http::drive(cx) });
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
pub(super) fn next(at: usize, waker: &Waker) -> Option<String> {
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
pub(super) unsafe fn write(out: *mut Frame, text: &[u8]) -> Option<()> {
    let payload = HEAP.get()?.text(text);
    // SAFETY: the caller's slot for a `Poll<Option<WsMessage>>`, which a ready
    // text frame shares its layout with.
    unsafe {
        out.write(Frame {
            tag: TEXT_TAG,
            payload,
        });
    }
    Some(())
}
