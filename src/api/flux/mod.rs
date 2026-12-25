//! Discord's gateway events, like `MESSAGE_CREATE`: what the Flux dispatcher
//! carried in the old client.
//!
//! [`dispatch`] hands the client an event as if its gateway had sent it, so all of
//! the client takes part. [`intercept`] stands between the client and what
//! listens to events: notifications, sounds and other features. The stores have
//! read an event by then, so dropping one does not undo it there.
mod event;
mod observers;
mod stream;

use crate::{
    api::http::memory::HEAP,
    engine::{
        find::gateway::{self, Gateway as Found},
        hook,
        image::{Image, Segment},
        index::Index,
    },
};
pub use event::{Action, Event, Intercept};
use observers::{REGISTER, RegisterFn, SEGMENTS, register_detour};
use std::{
    sync::{PoisonError, RwLock},
    task::Waker,
};
pub use stream::dispatch;
use stream::{GATEWAY, IDLE, POLLS, PollFn, poll_detour};

static INTERCEPTS: RwLock<Vec<Intercept>> = RwLock::new(Vec::new());

/// Has `intercept` decide on every event before anything that listens hears of
/// it. The first that does not let it pass wins. It runs on a thread of the
/// client's, so it must be quick.
pub fn intercept(intercept: Intercept) {
    INTERCEPTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(intercept);
}

/// Whether a gateway connection is open.
pub(super) fn connected() -> bool {
    GATEWAY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .streams
        .iter()
        .any(|stream| stream.polled.elapsed() < IDLE)
}

/// Has every gateway connection polled again soon.
pub(super) fn wake() {
    let wakers = GATEWAY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .streams
        .iter()
        .map(|stream| stream.waker.clone())
        .collect::<Vec<_>>();
    wakers.into_iter().for_each(Waker::wake);
}

pub(super) fn locate(index: &Index) -> Result<Found, String> {
    gateway::find(index)
}

/// Needs Discord's allocator, which the HTTP API finds.
pub(super) fn install(image: &Image, found: Found) -> Result<(), String> {
    if HEAP.get().is_none() {
        return Err("Discord's allocator was not found".into());
    }
    let _ = SEGMENTS.set(
        image
            .segments
            .iter()
            .filter(|segment: &&Segment| !segment.executable())
            .map(|segment| (segment.addr, segment.addr + segment.bytes.len()))
            .collect(),
    );
    let detours = [poll_detour::<0> as PollFn, poll_detour::<1>];
    let mut writes = Vec::new();
    // SAFETY: Discord's threads have not started. The locators found each
    // function and table slot by how Discord uses it.
    unsafe {
        let original = hook::entry(found.register, register_detour as *const () as usize)?;
        let _ = REGISTER.set(std::mem::transmute::<usize, RegisterFn>(original));
        for ((stream, detour), slot) in found.streams.iter().zip(detours).zip(&POLLS) {
            let _ = slot.set(std::mem::transmute::<usize, PollFn>(stream.poll_next));
            writes.extend(stream.slots.iter().map(|&at| (at, detour as usize)));
        }
        hook::words(&writes)?;
    }
    Ok(())
}
