//! Marks an element on Discord's window, the way Discord marks one for a debugger.
use super::{WINDOW, ask, shows};
use crate::{
    engine::patch::{Patch, function, keep},
    plugins::dev_tools::find::{Highlight, NODE, highlight},
    ui::{Div, SharedString},
};
use std::{collections::HashMap, ffi::c_void, mem::MaybeUninit, slice, sync::OnceLock};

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
unsafe extern "C" fn draw_detour(
    out: *mut Div,
    mark: *const c_void,
    window: *mut c_void,
    context: *const *mut c_void,
) -> *mut Div {
    let none = nothing();
    // SAFETY: the view's live context, which starts with the app.
    let mark = if unsafe { shows(context.read()) } {
        mark
    } else {
        unsafe { ask(false) };
        none.as_ptr().cast()
    };
    unsafe { DRAW.wait()(out, mark, window, context) }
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

/// Marks the element `id` with `label`, or none if it is nowhere on the window, and tells
/// where it is.
///
/// # Safety
/// `app` is the live app, on its thread, while nothing is drawn.
pub(super) unsafe fn mark(id: &str, label: &str, app: *mut c_void) -> Option<Bounds> {
    let window = WINDOW.get();
    let set = SET.get().filter(|_| !window.is_null())?;
    let bounds = id
        .parse()
        .ok()
        .and_then(|id| unsafe { all(window) }.remove(&id));
    let mut mark = bounds.map_or_else(nothing, |bounds| {
        MaybeUninit::new(Mark {
            label: SharedString::new(crate::ui::keep(label)),
            bounds,
        })
    });
    // SAFETY: Discord's live window. The mark is given away.
    unsafe { set(&raw mut mark, window.cast_mut().cast(), app) };
    bounds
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
