//! Has the shortcut open the tools in a window of their own, and close it.
use super::{
    find::{Window, window},
    patch::enabled,
};
use crate::engine::patch::{Patch, call, function, keep};
use std::{cell::Cell, ffi::c_void, sync::OnceLock};

/// A GPUI window's `AnyWindowHandle`: its id, then the name and the id of the type of what
/// is in it.
type Handle = [usize; 5];

type ShortcutFn = unsafe extern "C" fn(*mut c_void, *const u8, *mut c_void);
type ShowFn = unsafe extern "C" fn(bool, *mut c_void);
type OpenFn = unsafe extern "C" fn(*mut c_void, *const Handle);

type StateFn = unsafe extern "C" fn(*mut c_void) -> *const u32;
type MiddleFn = unsafe extern "C" fn(*mut c_void, u64, u64, *mut c_void, f32, f32) -> *mut c_void;
type CloseFn = unsafe extern "C" fn(*mut c_void);

static SHORTCUT: OnceLock<ShortcutFn> = OnceLock::new();
static SHOW: OnceLock<ShowFn> = OnceLock::new();
static OPEN: OnceLock<OpenFn> = OnceLock::new();
static STATE: OnceLock<StateFn> = OnceLock::new();
static CLOSE: OnceLock<CloseFn> = OnceLock::new();
static MIDDLE: OnceLock<MiddleFn> = OnceLock::new();
static HANDLE: OnceLock<usize> = OnceLock::new();

thread_local! {
    /// The window that the shortcut is being handled in.
    static FROM: Cell<Option<Handle>> = const { Cell::new(None) };
}

pub(crate) static PATCH: Patch<Window> = Patch {
    name: "The tools' own window",
    find: |discord| window(discord.index),
    replacement: &[
        call(|found| found.show, &SHOW, show_detour),
        function(|found| found.shortcut, &SHORTCUT, shortcut_detour),
        call(|found| found.middle, &MIDDLE, middle_detour),
        keep(|found| found.open, &OPEN),
        keep(|found| found.state, &STATE),
        keep(|found| found.close, &CLOSE),
    ],
    ready: |found| {
        let _ = HANDLE.set(found.handle);
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn shortcut_detour(view: *mut c_void, window: *const u8, context: *mut c_void) {
    super::elements::note(window);
    let handle = HANDLE.get().filter(|_| enabled() && !window.is_null());
    // SAFETY: the live window, which keeps its handle there.
    FROM.set(handle.map(|&at| unsafe { window.add(at).cast::<Handle>().read() }));
    unsafe { SHORTCUT.wait()(view, window, context) };
    FROM.set(None);
}

/// Whether the tools have a window of their own.
///
/// # Safety
/// `app` is the live app, on its thread.
pub(super) unsafe fn shown(app: *mut c_void) -> bool {
    let state = STATE.get().map(|state| unsafe { state(app) });
    state.is_some_and(|state| !state.is_null() && unsafe { state.read() } != 0)
}

/// Opens larger, so that the filters of requests fit in a row. No larger than the screen,
/// which is seen to in there.
unsafe extern "C" fn middle_detour(
    out: *mut c_void,
    any: u64,
    display: u64,
    app: *mut c_void,
    width: f32,
    height: f32,
) -> *mut c_void {
    let [wider, taller] = if enabled() { [1.375, 1.2] } else { [1.0, 1.0] };
    unsafe { MIDDLE.wait()(out, any, display, app, width * wider, height * taller) }
}

/// Hiding them in Discord's window is left to it.
unsafe extern "C" fn show_detour(show: bool, app: *mut c_void) {
    let theirs = || unsafe { SHOW.wait()(show, app) };
    let Some(handle) = FROM.get().filter(|_| show) else {
        return theirs();
    };
    let (Some(open), Some(state), Some(close)) = (OPEN.get(), STATE.get(), CLOSE.get()) else {
        return theirs();
    };
    // SAFETY: as Discord does with its button for the window, and as its own closes.
    unsafe {
        let state = state(app);
        if state.is_null() || state.read() == 0 {
            open(app, &handle);
        } else {
            close(app);
        }
    }
}
