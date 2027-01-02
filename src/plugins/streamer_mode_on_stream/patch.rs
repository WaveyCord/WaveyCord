//! Toggles streamer mode on the client thread when the current user starts or stops streaming.
use super::{
    find::{self, StreamerMode},
    settings::SETTINGS,
};
use crate::{
    api::{
        flux::{Action, Event},
        user,
    },
    engine::patch::{Patch, function, keep},
};
use serde::Deserialize;
use std::{
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicI8, Ordering},
    },
};

type SetActiveFn = unsafe extern "C" fn(enabled: bool, is_auto: bool, cx: *mut c_void);
type TickFn = unsafe extern "C" fn(cx: *mut c_void) -> bool;

static SET_ACTIVE: OnceLock<SetActiveFn> = OnceLock::new();
static TICK: OnceLock<TickFn> = OnceLock::new();
/// Pending streamer mode update: `-1` for none, `0` for off, `1` for on.
static PENDING: AtomicI8 = AtomicI8::new(-1);

pub fn ready() -> bool {
    SET_ACTIVE.get().is_some() && TICK.get().is_some()
}

pub(crate) static PATCH: Patch<StreamerMode> = Patch {
    name: "Streamer mode toggle",
    find: |discord| find::find(discord.index),
    replacement: &[
        keep(|found| found.set_active, &SET_ACTIVE),
        function(|found| found.tick, &TICK, tick_detour),
    ],
    ..Patch::BASE
};

#[derive(Deserialize)]
struct StreamEvent {
    #[serde(alias = "streamKey")]
    stream_key: Option<String>,
}

/// Returns the streamer mode state requested by a stream event for `current_user`.
pub(super) fn desired_state(event_name: &str, stream_key: &str, current_user: u64) -> Option<bool> {
    if current_user == 0 {
        return None;
    }
    let target = match event_name {
        "STREAM_CREATE" => true,
        "STREAM_DELETE" => false,
        _ => return None,
    };
    let uid = current_user.to_string();
    let owner = stream_key.rsplit(':').next()?;
    (owner == uid).then_some(target)
}

/// Observes `STREAM_CREATE` and `STREAM_DELETE` gateway events to queue a toggle on the next tick.
pub(super) fn observe(event: &Event<'_>) -> Action {
    if event.name != "STREAM_CREATE" && event.name != "STREAM_DELETE" {
        return Action::Pass;
    }
    if !SETTINGS.get().enabled {
        return Action::Pass;
    }
    let Some(current_user) = user::current() else {
        return Action::Pass;
    };
    let Some(stream_key) = event.read::<StreamEvent>().and_then(|ev| ev.stream_key) else {
        return Action::Pass;
    };
    if let Some(enabled) = desired_state(event.name, &stream_key, current_user) {
        PENDING.store(i8::from(enabled), Ordering::Release);
    }
    Action::Pass
}

unsafe extern "C" fn tick_detour(cx: *mut c_void) -> bool {
    let result = unsafe { TICK.wait()(cx) };
    if !cx.is_null() {
        let pending = PENDING.swap(-1, Ordering::AcqRel);
        if pending == 0 || pending == 1 {
            let _ = std::panic::catch_unwind(|| unsafe {
                SET_ACTIVE.wait()(pending == 1, false, cx);
            });
        }
    }
    result
}
