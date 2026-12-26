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
        find::gateway::{self, Gateway},
        hook,
        patch::{Patch, function},
    },
};
pub use event::{Action, Event, Intercept};
use observers::{REGISTER, SEGMENTS, register_detour};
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

/// Goes in after HTTP, which finds Discord's allocator.
pub(super) static PATCH: Patch<(Gateway, Vec<(usize, usize)>)> = Patch {
    name: "Gateway events",
    plugins: &[
        "MessageLogger",
        "PlatformIndicators",
        "ReadAllNotificationsButton",
    ],
    find: |discord| {
        let segments = discord.index.image.segments.iter();
        let data = segments
            .filter(|segment| !segment.executable())
            .map(|segment| (segment.addr, segment.addr + segment.bytes.len()));
        Ok((gateway::find(discord.index)?, data.collect()))
    },
    replacement: &[function(
        |found| found.0.register,
        &REGISTER,
        register_detour,
    )],
    ready: |(found, data)| {
        if HEAP.get().is_none() {
            return Err("Discord's allocator was not found".into());
        }
        let _ = SEGMENTS.set(data);
        let detours = [poll_detour::<0> as PollFn, poll_detour::<1>];
        let mut writes = Vec::new();
        // SAFETY: Discord's threads have not started, and this is what the slots of the
        // tables that were found have.
        unsafe {
            for ((stream, detour), slot) in found.streams.iter().zip(detours).zip(&POLLS) {
                let _ = slot.set(std::mem::transmute::<usize, PollFn>(stream.poll_next));
                writes.extend(stream.slots.iter().map(|&at| (at, detour as usize)));
            }
            hook::words(&writes)
        }
    },
    ..Patch::BASE
};
