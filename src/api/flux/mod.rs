//! Discord's gateway events, like `MESSAGE_CREATE`: what the Flux dispatcher
//! carried in the old client.
//!
//! [`dispatch`] gives an event to Discord's own dispatcher, so all of the client takes
//! part, as it does in one from the gateway. [`intercept`] stands between the client and what
//! listens to events: notifications, sounds and other features. The stores have
//! read an event by then, so dropping one does not undo it there.
mod dispatch;
mod event;
mod observers;
mod stream;

use crate::engine::{
    find::gateway::{self, Gateway},
    hook,
    patch::{Patch, function, keep},
};
use dispatch::DISPATCH;
pub use dispatch::dispatch;
pub use event::{Action, Event, Intercept};
use observers::{REGISTER, SEGMENTS, register_detour};
use std::sync::{PoisonError, RwLock};
use stream::{POLLS, PollFn, poll_detour};
pub(super) use stream::{connected, wake};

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

pub(crate) static PATCH: Patch<(Gateway, Vec<(usize, usize)>)> = Patch {
    name: "Gateway events",
    find: |discord| {
        let segments = discord.index.image.segments.iter();
        let data = segments
            .filter(|segment| !segment.executable())
            .map(|segment| (segment.addr, segment.addr + segment.bytes.len()));
        Ok((gateway::find(discord.index)?, data.collect()))
    },
    replacement: &[
        function(|found| found.0.register, &REGISTER, register_detour),
        keep(|found| found.0.dispatch, &DISPATCH),
    ],
    ready: |(found, data)| {
        let _ = SEGMENTS.set(data);
        let detours = [poll_detour::<0> as PollFn, poll_detour::<1>];
        let mut writes = Vec::new();
        // SAFETY: Discord's threads have not started, and this is what the slots of the
        // tables that were found have.
        unsafe {
            for ((stream, detour), slot) in found.streams.iter().zip(detours).zip(&POLLS) {
                let _ = slot.set(crate::engine::patch::fn_at::<PollFn>(stream.poll_next));
                writes.extend(stream.slots.iter().map(|&at| (at, detour as usize)));
            }
            hook::words(&writes)
        }
    },
    ..Patch::BASE
};
