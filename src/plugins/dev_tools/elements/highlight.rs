//! Marks an element on Discord's window, the way Discord marks one for a debugger.
use super::{WINDOW, ask, shows};
use crate::{
    engine::patch::{Patch, function, keep},
    plugins::dev_tools::find::{Highlight, NODE, highlight},
    ui::{Div, SharedString},
};
use std::{ffi::c_void, mem::MaybeUninit, slice, sync::OnceLock};

/// `x`, `y`, and how wide and high.
type Bounds = [f32; 4];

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

/// Marks the element `id` with `label`, or none if it is nowhere on the window.
///
/// # Safety
/// `app` is the live app, on its thread, while nothing is drawn.
pub(super) unsafe fn mark(id: &str, label: &str, app: *mut c_void) {
    let window = WINDOW.get();
    let Some(set) = SET.get().filter(|_| !window.is_null()) else {
        return;
    };
    let bounds = id.parse().ok().and_then(|id| unsafe { bounds(window, id) });
    let mut mark = bounds.map_or_else(nothing, |bounds| {
        MaybeUninit::new(Mark {
            label: SharedString::new(crate::ui::keep(label)),
            bounds,
        })
    });
    // SAFETY: Discord's live window. The mark is given away.
    unsafe { set(&raw mut mark, window.cast_mut().cast(), app) };
}

/// Where the element `id` was when `window` was last drawn, in units of the window.
unsafe fn bounds(window: *const u8, id: u64) -> Option<Bounds> {
    /// What is known of an element: a kind, then as much as the largest takes.
    type Property = [u64; 5];
    const BOUNDS: u8 = 0x19;
    let (at, scale) = (*NODES.get()?, *SCALE.get()?);
    // SAFETY: the live window's own `Vec` of elements, in each of which are its id and
    // another `Vec` of what is known of it.
    unsafe {
        let scale = window.add(scale).cast::<f32>().read();
        let [start, count] = window.add(at).cast::<[usize; 2]>().read();
        if start == 0 || count > 1 << 20 {
            return None;
        }
        let nodes = (0..count).map(|node| start + node * NODE);
        let mut nodes = nodes.map(|at| std::ptr::with_exposed_provenance::<[usize; 4]>(at).read());
        let [_, _, known, count] = nodes.find(|node| node[0] as u64 == id)?;
        if known == 0 || count > 1 << 8 {
            return None;
        }
        let known = std::ptr::with_exposed_provenance::<Property>(known);
        let mut known = slice::from_raw_parts(known, count).iter();
        let found = known.find(|property| property[0] as u8 == BOUNDS)?;
        let [_, x0, y0, x1, y1] = found.map(|edge| f64::from_bits(edge) as f32 / scale);
        let bounds = [x0, y0, x1 - x0, y1 - y0];
        let shown = bounds.iter().all(|it| it.is_finite()) && bounds[2] > 0.0 && bounds[3] > 0.0;
        shown.then_some(bounds)
    }
}
