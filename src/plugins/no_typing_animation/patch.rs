//! Tells whether the dots that show that someone types move.
use super::{
    find::{TIMES, Typing, find},
    settings::SETTINGS,
};
use crate::engine::patch::{Patch, function, optional_function};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
struct Time {
    seconds: u64,
    nanoseconds: u32,
}

/// How long an animation takes, then how long with less motion, as Discord keeps it.
#[repr(C)]
struct Animation {
    times: [Time; 2],
    rest: [u64; 6],
}

const fn time((seconds, nanoseconds): (u64, u32)) -> Time {
    Time {
        seconds,
        nanoseconds,
    }
}

/// Takes no time, so that Discord draws it still and does not ask for another frame.
static STILL: Animation = Animation {
    times: [time((0, 0)); 2],
    rest: [0; 6],
};

/// An `Option<f32>`, in the two registers that Discord gives it in.
#[repr(C)]
struct Phase(u64, f64);

/// `phase(id, &animation, window, cx) -> Option<f32>`.
type PhaseFn = unsafe extern "C" fn(usize, *const Animation, usize, usize) -> Phase;
/// `phase(id, _, _, &animation, window, cx) -> Option<f32>`.
type PhaseSixFn =
    unsafe extern "C" fn(usize, usize, usize, *const Animation, usize, usize) -> Phase;
/// `named(name, length, &animation, window, cx) -> Option<f32>`.
type NamedFn = unsafe extern "C" fn(usize, usize, *const Animation, usize, usize) -> Phase;

static PHASE: OnceLock<PhaseFn> = OnceLock::new();
static PHASE_SIX: OnceLock<PhaseSixFn> = OnceLock::new();
static NAMED: OnceLock<NamedFn> = OnceLock::new();

pub fn ready() -> bool {
    NAMED.get().is_some()
}

pub(crate) static PATCH: Patch<Typing> = Patch {
    name: "Typing dots",
    find: |discord| find(discord.index),
    replacement: &[
        optional_function(|found| found.phase, &PHASE, phase_detour),
        optional_function(|found| found.phase_six, &PHASE_SIX, phase_six_detour),
        function(|found| found.named, &NAMED, named_detour),
    ],
    ..Patch::BASE
};

/// The animation to go by instead of `animation`.
///
/// # Safety
/// `animation` is one of Discord's.
unsafe fn instead(animation: *const Animation) -> *const Animation {
    let dots = unsafe { (*animation).times } == TIMES.map(time);
    if dots && enabled() {
        return &raw const STILL;
    }
    animation
}

unsafe extern "C" fn phase_detour(
    id: usize,
    animation: *const Animation,
    window: usize,
    cx: usize,
) -> Phase {
    unsafe { PHASE.wait()(id, instead(animation), window, cx) }
}

unsafe extern "C" fn phase_six_detour(
    id: usize,
    a: usize,
    b: usize,
    animation: *const Animation,
    window: usize,
    cx: usize,
) -> Phase {
    unsafe { PHASE_SIX.wait()(id, a, b, instead(animation), window, cx) }
}

unsafe extern "C" fn named_detour(
    name: usize,
    length: usize,
    animation: *const Animation,
    window: usize,
    cx: usize,
) -> Phase {
    unsafe { NAMED.wait()(name, length, instead(animation), window, cx) }
}

fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}
