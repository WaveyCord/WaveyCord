//! Marks an element on Discord's window, the way Discord marks one for a debugger.
use super::{STATE, WINDOW, ask, note, shows, sync};
use crate::{
    api::messages,
    engine::patch::{Patch, function, keep},
    plugins::dev_tools::find::{Highlight, NODE, highlight},
    ui::{Div, SharedString},
};
use std::{
    cell::Cell,
    collections::HashMap,
    ffi::c_void,
    mem::MaybeUninit,
    panic::{AssertUnwindSafe, catch_unwind},
    slice,
    sync::OnceLock,
    time::{Duration, Instant},
};

/// Minimum interval between automatic Elements tree reloads while Discord is changing.
const RELOAD_INTERVAL: Duration = Duration::from_millis(250);

thread_local! {
    /// Fingerprint of the live element bounds from the last auto-reload.
    static LAST_FINGERPRINT: Cell<Option<u64>> = const { Cell::new(None) };
    /// When the Elements tree last auto-reloaded.
    static LAST_RELOAD: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// `x`, `y`, and how wide and high.
pub(super) type Bounds = [f32; 4];

#[repr(C)]
struct Mark {
    label: SharedString,
    bounds: Bounds,
}

/// The tag of a label where there is no mark.
const NONE: u8 = 0xfe;

type SetFn = unsafe extern "C" fn(*mut MaybeUninit<Mark>, *mut c_void, *mut c_void);
type RefreshFn = unsafe extern "C" fn(*const u8, *mut c_void);
type DrawFn =
    unsafe extern "C" fn(*mut Div, *const c_void, *mut c_void, *const *mut c_void) -> *mut Div;

static SET: OnceLock<SetFn> = OnceLock::new();
static DRAW: OnceLock<DrawFn> = OnceLock::new();
static REFRESH: OnceLock<RefreshFn> = OnceLock::new();
static NODES: OnceLock<usize> = OnceLock::new();
static SCALE: OnceLock<usize> = OnceLock::new();
static HEIGHT: OnceLock<usize> = OnceLock::new();

pub(crate) static PATCH: Patch<Highlight> = Patch {
    name: "Marking an element",
    find: |discord| highlight(discord.index),
    replacement: &[
        function(|found| found.draw, &DRAW, draw_detour),
        keep(|found| found.set, &SET),
        keep(|found| found.refresh, &REFRESH),
    ],
    ready: |found| {
        let _ = NODES.set(found.nodes);
        let _ = SCALE.set(found.scale);
        let _ = HEIGHT.set(found.height);
        Ok(())
    },
    ..Patch::BASE
};

/// No mark, in as much room as one takes.
fn nothing() -> MaybeUninit<Mark> {
    let mut mark = MaybeUninit::<Mark>::zeroed();
    // SAFETY: its first byte.
    unsafe { mark.as_mut_ptr().cast::<u8>().write(NONE) };
    mark
}

/// Once the tools are closed or show another page, there is nothing to mark.
/// While open, auto-reloads the Elements tree when Discord changes and follows the selected
/// element's live clipped bounds across scrolls.
unsafe extern "C" fn draw_detour(
    out: *mut Div,
    mark: *const c_void,
    window: *mut c_void,
    context: *const *mut c_void,
) -> *mut Div {
    if !window.is_null() {
        note(window.cast());
    }
    let none = nothing();
    let live;
    // SAFETY: the view's live context, which starts with the app.
    let app = if context.is_null() {
        std::ptr::null_mut()
    } else {
        unsafe { context.read() }
    };
    let mark = if !app.is_null() && unsafe { shows(app) } {
        let chosen = catch_unwind(AssertUnwindSafe(|| unsafe {
            ask(true);
            let live_bounds = all(window.cast());
            auto_reload(&live_bounds, app);
            STATE.with(|cell| {
                let state = cell.try_borrow().ok()?;
                let id = state.chosen.as_ref()?;
                let label = state.tree.text(id)?;
                let bounds = state.tree.clipped(id, &live_bounds);
                Some((label, bounds))
            })
        }))
        .ok()
        .flatten();
        match chosen {
            Some((label, Some(bounds))) => {
                live = MaybeUninit::new(Mark {
                    label: SharedString::new(crate::ui::keep(&label)),
                    bounds,
                });
                live.as_ptr().cast()
            }
            Some((_, None)) => none.as_ptr().cast(),
            None => mark,
        }
    } else {
        LAST_FINGERPRINT.set(None);
        LAST_RELOAD.set(None);
        STATE.with(|cell| {
            if let Ok(mut state) = cell.try_borrow_mut() {
                state.view = None;
            }
        });
        unsafe { ask(false) };
        none.as_ptr().cast()
    };
    unsafe { DRAW.wait()(out, mark, window, context) }
}

/// Reloads the Elements tree and schedules a DevTools redraw when live elements change,
/// throttled so animations and scrolling stay responsive.
unsafe fn auto_reload(bounds: &HashMap<u64, Bounds>, app: *mut c_void) {
    let fp = fingerprint(bounds);
    if LAST_FINGERPRINT.get() == Some(fp) {
        return;
    }
    let now = Instant::now();
    if LAST_RELOAD
        .get()
        .is_some_and(|last| now.duration_since(last) < RELOAD_INTERVAL)
    {
        return;
    }
    LAST_FINGERPRINT.set(Some(fp));
    LAST_RELOAD.set(Some(now));
    // SAFETY: Discord's live main window, on the render thread.
    unsafe { sync() };
    let view = STATE.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        if let Some(id) = state.chosen.as_deref() {
            state.bounds = state.tree.clipped(id, bounds);
        }
        state.view
    });
    if let Some(view) = view {
        // SAFETY: the live app of the current render.
        unsafe { messages::redraw(Some(view), app) };
    }
}

/// Order-independent hash of live element IDs and quantized bounds.
fn fingerprint(bounds: &HashMap<u64, Bounds>) -> u64 {
    let mut acc = (bounds.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for (&id, &[x, y, w, h]) in bounds {
        let mut entry = id.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        for coord in [x, y, w, h] {
            entry = entry
                .rotate_left(13)
                .wrapping_add((coord.round() as i32 as u32) as u64);
        }
        acc ^= entry.wrapping_mul(0x94D0_49BB_1331_11EB);
    }
    acc
}

/// Has all of Discord's window drawn anew, once nothing is being drawn.
///
/// # Safety
/// `app` is the live app, on its thread.
pub(super) unsafe fn refresh(app: *mut c_void) {
    let window = WINDOW.get();
    if let Some(refresh) = REFRESH.get().filter(|_| !window.is_null()) {
        // SAFETY: Discord's live window.
        unsafe { refresh(window, app) };
    }
}

/// Marks `bounds` with `label`, or clears the mark if `bounds` is `None`.
///
/// # Safety
/// `app` is the live app, on its thread, while nothing is drawn.
pub(super) unsafe fn show(label: &str, bounds: Option<Bounds>, app: *mut c_void) {
    let window = WINDOW.get();
    let Some(set) = SET.get().filter(|_| !window.is_null()) else {
        return;
    };
    let mut mark = bounds.map_or_else(nothing, |bounds| {
        MaybeUninit::new(Mark {
            label: SharedString::new(crate::ui::keep(label)),
            bounds,
        })
    });
    // SAFETY: Discord's live window. The mark is given away.
    unsafe { set(&raw mut mark, window.cast_mut().cast(), app) };
}

/// How high a window is, in its own units.
///
/// # Safety
/// It is a live one, on its thread.
pub(super) unsafe fn height(window: *const u8) -> Option<f32> {
    let &at = HEIGHT.get()?;
    // SAFETY: a number that the live window has there.
    let height = unsafe { window.add(at).cast::<f32>().read() };
    (100.0..100_000.0).contains(&height).then_some(height)
}

/// Where each element was when `window` was last drawn, by its id, in units of the window.
///
/// # Safety
/// It is Discord's live window, on its thread, or null.
pub(super) unsafe fn all(window: *const u8) -> HashMap<u64, Bounds> {
    let (Some(&at), Some(&scale)) = (NODES.get(), SCALE.get()) else {
        return HashMap::new();
    };
    if window.is_null() {
        return HashMap::new();
    }
    // SAFETY: the live window's own `Vec` of elements.
    unsafe {
        let scale = window.add(scale).cast::<f32>().read();
        let [start, count] = window.add(at).cast::<[usize; 2]>().read();
        if start == 0 || count > 1 << 20 {
            return HashMap::new();
        }
        let nodes = (0..count).map(|node| start + node * NODE);
        nodes.filter_map(|node| bounds(node, scale)).collect()
    }
}

/// The id of the element at `node`, and where it is.
///
/// # Safety
/// It is a live one. In it are its id and a `Vec` of what is known of it.
unsafe fn bounds(node: usize, scale: f32) -> Option<(u64, Bounds)> {
    /// What is known of an element: a kind, then as much as the largest takes.
    type Property = [u64; 5];
    const BOUNDS: u8 = 0x19;
    let known = unsafe {
        let [id, _, known, count] = std::ptr::with_exposed_provenance::<[usize; 4]>(node).read();
        if known == 0 || count > 1 << 8 {
            return None;
        }
        let known = std::ptr::with_exposed_provenance::<Property>(known);
        let mut known = slice::from_raw_parts(known, count).iter();
        (id, known.find(|property| property[0] as u8 == BOUNDS)?)
    };
    let (id, [_, edges @ ..]) = known;
    let [x0, y0, x1, y1] = edges.map(|edge| f64::from_bits(edge) as f32 / scale);
    let bounds = [x0, y0, x1 - x0, y1 - y0];
    let shown = bounds.iter().all(|it| it.is_finite()) && bounds[2] > 0.0 && bounds[3] > 0.0;
    shown.then_some((id as u64, bounds))
}
