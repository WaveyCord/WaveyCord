//! Selects the element that is pointed at on Discord's window.
use super::{STATE, WINDOW, again, ask, highlight, mark, shows, sync};
use crate::{
    api::App,
    engine::patch::{Patch, function, keep},
    plugins::dev_tools::find::{Pick, pick},
};
use std::{cell::Cell, ffi::c_void, sync::OnceLock};

/// What was pointed at, in units of the window.
#[repr(C)]
#[derive(Default)]
struct Pointed {
    over: Point,
    pressed: Point,
    rest: [u32; 4],
}

#[repr(C)]
#[derive(Default)]
struct Point {
    some: u32,
    at: [f32; 2],
}

type SetFn = unsafe extern "C" fn(*mut Pointed, u32, *mut c_void, *mut c_void) -> *mut Pointed;
type MovedFn = unsafe extern "C" fn(*mut c_void, *const [f32; 2], u32, *mut c_void);
type PressedFn = unsafe extern "C" fn(*mut c_void, *const c_void, u32, *mut c_void, *mut c_void);

const OFF: u32 = 0;
const ON: u32 = 1;
const ASK: u32 = 2;

static SET: OnceLock<SetFn> = OnceLock::new();
static MOVED: OnceLock<MovedFn> = OnceLock::new();
static PRESSED: OnceLock<PressedFn> = OnceLock::new();

thread_local! {
    /// Whether it was us who had the mouse point.
    static PICKING: Cell<bool> = const { Cell::new(false) };
}

pub(crate) static PATCH: Patch<Pick> = Patch {
    name: "Picking an element",
    find: |discord| pick(discord.index),
    replacement: &[
        function(|found| found.moved, &MOVED, moved_detour),
        function(|found| found.pressed, &PRESSED, pressed_detour),
        keep(|found| found.set, &SET),
    ],
    ..Patch::BASE
};

/// Whether the mouse is pointing, if it can.
pub(super) fn picking() -> Option<bool> {
    SET.get().map(|_| PICKING.get())
}

pub(super) fn turn(app: &App) {
    let next = if PICKING.get() { OFF } else { ON };
    // SAFETY: the live app, for the length of a click.
    unsafe {
        if next == ON {
            ask(true);
            sync();
        }
        set(next, app.as_ptr());
    }
}

/// # Safety
/// `app` is the live app, on its thread, while nothing is drawn.
unsafe fn set(mode: u32, app: *mut c_void) -> Pointed {
    let mut out = Pointed::default();
    let window = WINDOW.get();
    if let Some(set) = SET.get().filter(|_| !window.is_null()) {
        // SAFETY: Discord's live window.
        unsafe { set(&raw mut out, mode, window.cast_mut().cast(), app) };
        if mode != ASK {
            PICKING.set(mode == ON);
        }
    }
    out
}

/// Marks what the mouse is over.
unsafe extern "C" fn moved_detour(
    view: *mut c_void,
    event: *const [f32; 2],
    phase: u32,
    app: *mut c_void,
) {
    // SAFETY: a live event, which starts with where the mouse is.
    let at = unsafe { event.read() };
    unsafe { MOVED.wait()(view, event, phase, app) };
    if phase == 0 || !PICKING.get() {
        return;
    }
    let _ = std::panic::catch_unwind(|| unsafe {
        // The tools may be closed by now, and the window is not to be left like this.
        if !shows(app) {
            set(OFF, app);
            return;
        }
        select(at, app);
    });
}

/// Selects what was pressed, after which the mouse does as ever.
unsafe extern "C" fn pressed_detour(
    view: *mut c_void,
    event: *const c_void,
    phase: u32,
    window: *mut c_void,
    app: *mut c_void,
) {
    unsafe { PRESSED.wait()(view, event, phase, window, app) };
    if phase == 0 || !PICKING.get() {
        return;
    }
    let _ = std::panic::catch_unwind(|| unsafe {
        let pressed = set(ASK, app).pressed;
        if pressed.some != 1 {
            return;
        }
        set(OFF, app);
        select(pressed.at, app);
        STATE.with_borrow_mut(|state| {
            let Some(id) = state.chosen.clone() else {
                return;
            };
            state.search.clear();
            state.turned = state.tree.reveal(&id);
            let lines = state.tree.lines(&state.turned);
            let at = lines.iter().position(|line| line.id == id);
            // With a few of those before it, unless it is near the top anyway.
            state.above = at.filter(|&at| at > 20).map_or(0, |at| at - 8);
        });
        again(&App::new(app));
    });
}

/// Has the element at a point be the selected one, and marks it.
unsafe fn select(at: [f32; 2], app: *mut c_void) {
    // SAFETY: Discord's live window.
    let bounds = unsafe { highlight::all(WINDOW.get()) };
    let stale = STATE.with_borrow(|state| {
        state.tree.count() == 0 || bounds.keys().any(|&id| !state.tree.has(id))
    });
    if stale {
        // SAFETY: Discord's live window, on its thread.
        unsafe { sync() };
    }
    let changed = STATE.with_borrow_mut(|state| {
        let found = state.tree.at(at, &bounds);
        let changed = found.is_some() && found != state.chosen;
        if changed {
            state.chosen = found;
        }
        changed
    });
    if changed {
        // SAFETY: the live app, on its thread.
        mark(&unsafe { App::new(app) });
    }
}
