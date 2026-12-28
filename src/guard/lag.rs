//! Circuit breaker for UI-thread lag spikes and repeated panics per guard [`Part`].
use super::{PART_COUNT, Part, now};
use crate::log;
use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::Duration,
};

/// Single WaveyCord UI call above this logs a rate-limited slow warning and counts a strike.
const SLOW_CALL_US: u64 = 25_000;
/// Single WaveyCord UI call above this trips cooldown immediately.
const STALL_CALL_US: u64 = 250_000;
/// Rolling window for cumulative UI-thread work.
const BUDGET_WINDOW_MS: u64 = 1_000;
/// Cumulative WaveyCord UI work within `BUDGET_WINDOW_MS` that trips cooldown.
const BUDGET_US: u64 = 400_000;
/// Rolling window for counting slow-call strikes.
const STRIKE_WINDOW_MS: u64 = 5_000;
/// Slow calls within `STRIKE_WINDOW_MS` before tripping cooldown.
const MAX_STRIKES: u32 = 6;
/// Cooldown duration after a lag trip.
const COOLDOWN_MS: u64 = 15_000;
/// Trips before disabling the part for the rest of the session.
const MAX_TRIPS: u32 = 3;
/// Caught panics before disabling the part for the rest of the session.
const MAX_PANICS: u32 = 3;
/// Minimum interval between slow-call log warnings per part.
const WARN_INTERVAL_MS: u64 = 2_000;
/// How often the fast path checks whether the 1-second budget window rolled over.
const WINDOW_CHECK_MASK: u32 = 0xFF;

const DISABLED: u64 = u64::MAX;

struct Slot {
    /// `0` = active, `DISABLED` = off for session, otherwise paused until unix ms.
    paused_until: AtomicU64,
    /// Fast-path cumulative microseconds in the current budget window.
    window_us: AtomicU64,
    /// Call counter for periodic window resets without hitting the clock on every call.
    calls: AtomicU32,
    state: Mutex<State>,
}

impl Slot {
    const fn new() -> Self {
        Self {
            paused_until: AtomicU64::new(0),
            window_us: AtomicU64::new(0),
            calls: AtomicU32::new(0),
            state: Mutex::new(State::new()),
        }
    }
}

#[derive(Debug, Default)]
struct State {
    budget_start_ms: u64,
    strike_start_ms: u64,
    strikes: u32,
    trips: u32,
    panics: u32,
    last_warn_ms: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Ok,
    Warn { elapsed_ms: u64 },
    Pause { until_ms: u64, reason: &'static str },
    Disable { reason: &'static str },
}

impl State {
    const fn new() -> Self {
        Self {
            budget_start_ms: 0,
            strike_start_ms: 0,
            strikes: 0,
            trips: 0,
            panics: 0,
            last_warn_ms: 0,
        }
    }

    fn observe(&mut self, now_ms: u64, call_us: u64, accum_us: &mut u64) -> Outcome {
        if self.budget_start_ms == 0
            || now_ms.saturating_sub(self.budget_start_ms) >= BUDGET_WINDOW_MS
        {
            self.budget_start_ms = now_ms;
            *accum_us = call_us;
        }
        if call_us >= STALL_CALL_US {
            *accum_us = 0;
            self.strikes = 0;
            return self.trip(now_ms, "single UI stall");
        }
        if *accum_us >= BUDGET_US {
            *accum_us = 0;
            self.strikes = 0;
            return self.trip(now_ms, "sustained UI lag");
        }
        if call_us >= SLOW_CALL_US {
            if self.strike_start_ms == 0
                || now_ms.saturating_sub(self.strike_start_ms) >= STRIKE_WINDOW_MS
            {
                self.strike_start_ms = now_ms;
                self.strikes = 0;
            }
            self.strikes += 1;
            if self.strikes >= MAX_STRIKES {
                self.strikes = 0;
                *accum_us = 0;
                return self.trip(now_ms, "repeated slow UI calls");
            }
            if self.last_warn_ms == 0
                || now_ms.saturating_sub(self.last_warn_ms) >= WARN_INTERVAL_MS
            {
                self.last_warn_ms = now_ms;
                return Outcome::Warn {
                    elapsed_ms: call_us / 1_000,
                };
            }
        }
        Outcome::Ok
    }

    fn trip(&mut self, now_ms: u64, reason: &'static str) -> Outcome {
        self.trips += 1;
        if self.trips >= MAX_TRIPS {
            Outcome::Disable { reason }
        } else {
            Outcome::Pause {
                until_ms: now_ms.saturating_add(COOLDOWN_MS),
                reason,
            }
        }
    }

    fn panic(&mut self) -> bool {
        self.panics += 1;
        self.panics >= MAX_PANICS
    }
}

static SLOTS: [Slot; PART_COUNT] = [const { Slot::new() }; PART_COUNT];

pub(super) fn allowed(part: Part) -> bool {
    let slot = &SLOTS[part.index()];
    let until = slot.paused_until.load(Ordering::Relaxed);
    if until == 0 {
        return true;
    }
    if until == DISABLED {
        return false;
    }
    if now() < until {
        return false;
    }
    if slot
        .paused_until
        .compare_exchange(until, 0, Ordering::AcqRel, Ordering::Relaxed)
        .is_ok()
    {
        slot.window_us.store(0, Ordering::Relaxed);
        log::line(format_args!(
            "safety: resumed {part:?} after UI lag cooldown"
        ));
    }
    true
}

pub(super) fn panicked(part: Part, context: &str) {
    let slot = &SLOTS[part.index()];
    let disable = {
        let mut state = slot.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.panic()
    };
    if disable {
        slot.paused_until.store(DISABLED, Ordering::Release);
        log::line(format_args!(
            "safety: disabled {part:?} for this session after {MAX_PANICS} panics (last in {context})"
        ));
    } else {
        log::line(format_args!("safety: caught panic in {part:?} ({context})"));
    }
}

pub(super) fn record_ui(part: Part, elapsed: Duration) {
    let call_us = elapsed.as_micros().min(u64::MAX as u128) as u64;
    let slot = &SLOTS[part.index()];
    let accum = slot
        .window_us
        .fetch_add(call_us, Ordering::Relaxed)
        .saturating_add(call_us);
    let check_window = slot.calls.fetch_add(1, Ordering::Relaxed) & WINDOW_CHECK_MASK == 0;
    if call_us < SLOW_CALL_US && accum < BUDGET_US && !check_window {
        return;
    }
    let now_ms = now();
    let mut state = slot.state.lock().unwrap_or_else(PoisonError::into_inner);
    let mut current = slot.window_us.load(Ordering::Relaxed);
    let outcome = state.observe(now_ms, call_us, &mut current);
    slot.window_us.store(current, Ordering::Relaxed);
    drop(state);

    match outcome {
        Outcome::Ok => {}
        Outcome::Warn { elapsed_ms } => {
            log::line(format_args!(
                "safety: slow UI work in {part:?} ({elapsed_ms} ms)"
            ));
        }
        Outcome::Pause { until_ms, reason } => {
            slot.paused_until.store(until_ms, Ordering::Release);
            log::line(format_args!(
                "safety: pausing {part:?} for {}s due to {reason} ({} ms call)",
                COOLDOWN_MS / 1_000,
                call_us / 1_000
            ));
        }
        Outcome::Disable { reason } => {
            slot.paused_until.store(DISABLED, Ordering::Release);
            log::line(format_args!(
                "safety: disabled {part:?} for this session after {MAX_TRIPS} UI lag trips ({reason})"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_calls_over_time_reset_window_and_never_trip() {
        let mut state = State::new();
        let mut accum = 0;
        for step in 0..20_u64 {
            let t = 1_000 + step * 500;
            accum += 100_000;
            assert_eq!(state.observe(t, 1_000, &mut accum), Outcome::Ok);
        }
    }

    #[test]
    fn single_stall_pauses_then_repeated_trips_disable() {
        let mut state = State::new();
        let mut accum = STALL_CALL_US;
        assert_eq!(
            state.observe(1_000, STALL_CALL_US, &mut accum),
            Outcome::Pause {
                until_ms: 1_000 + COOLDOWN_MS,
                reason: "single UI stall"
            }
        );
        accum = STALL_CALL_US;
        assert_eq!(
            state.observe(20_000, STALL_CALL_US, &mut accum),
            Outcome::Pause {
                until_ms: 20_000 + COOLDOWN_MS,
                reason: "single UI stall"
            }
        );
        accum = STALL_CALL_US;
        assert_eq!(
            state.observe(40_000, STALL_CALL_US, &mut accum),
            Outcome::Disable {
                reason: "single UI stall"
            }
        );
    }

    #[test]
    fn sustained_budget_overrun_within_one_second_pauses() {
        let mut state = State::new();
        let mut accum = 100_000;
        assert_eq!(state.observe(1_000, 10_000, &mut accum), Outcome::Ok);
        accum = BUDGET_US;
        assert_eq!(
            state.observe(1_500, 10_000, &mut accum),
            Outcome::Pause {
                until_ms: 1_500 + COOLDOWN_MS,
                reason: "sustained UI lag"
            }
        );
    }

    #[test]
    fn repeated_slow_calls_warn_then_pause() {
        let mut state = State::new();
        let mut accum = 0;
        assert_eq!(
            state.observe(1_000, SLOW_CALL_US, &mut accum),
            Outcome::Warn { elapsed_ms: 25 }
        );
        // Within WARN_INTERVAL_MS, suppressed.
        assert_eq!(state.observe(1_500, SLOW_CALL_US, &mut accum), Outcome::Ok);
        for i in 2..MAX_STRIKES - 1 {
            let _ = state.observe(1_500 + u64::from(i) * 100, SLOW_CALL_US, &mut accum);
        }
        assert_eq!(
            state.observe(3_000, SLOW_CALL_US, &mut accum),
            Outcome::Pause {
                until_ms: 3_000 + COOLDOWN_MS,
                reason: "repeated slow UI calls"
            }
        );
    }

    #[test]
    fn panics_disable_after_limit() {
        let mut state = State::new();
        assert!(!state.panic());
        assert!(!state.panic());
        assert!(state.panic());
    }
}
