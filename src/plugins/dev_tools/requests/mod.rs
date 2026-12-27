//! Lays the page of requests out like the ones of browsers: one row of tools, and the
//! details of a request next to the list. All of it still is Discord's own.
mod columns;
mod name;
mod noise;
mod table;
mod tools;

use super::{
    details,
    find::{Requests, requests},
    patch::enabled,
};
use crate::{
    api::{
        App,
        messages::{self, ViewId},
    },
    engine::patch::{Patch, call, function, keep},
    ui::{self, AnyElement, Div},
};
pub(super) use noise::PATCH as NOISE;
use std::{cell::Cell, ffi::c_void, sync::OnceLock};
pub(super) use table::{PATCH as TABLE, let_go};
pub(super) use tools::PATCH as TOOLS;

type PageFn = unsafe extern "C" fn(*mut Div, *mut c_void, *mut c_void, *mut c_void) -> *mut Div;
type AddFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut c_void) -> *mut Div;
type DetailsFn =
    unsafe extern "C" fn(*mut AnyElement, *mut c_void, *mut c_void, *mut c_void) -> *mut AnyElement;
type TallFn = unsafe extern "C" fn(*mut Div, *mut Div, u64) -> *mut Div;
type WideFn = unsafe extern "C" fn(*mut Div, *mut Div) -> *mut Div;
type ClipFn = unsafe extern "C" fn(*mut Div, *mut Div) -> *mut Div;

static PAGE: OnceLock<PageFn> = OnceLock::new();
static SWITCH: OnceLock<AddFn> = OnceLock::new();
static LIST: OnceLock<AddFn> = OnceLock::new();
static DETAILS: OnceLock<DetailsFn> = OnceLock::new();
static TALL: OnceLock<TallFn> = OnceLock::new();
static WIDE: OnceLock<WideFn> = OnceLock::new();
static TABS: OnceLock<AddFn> = OnceLock::new();
static CLOSE: OnceLock<AddFn> = OnceLock::new();
static CLIP: OnceLock<ClipFn> = OnceLock::new();

thread_local! {
    /// What the page is being drawn with: itself, its window and its context.
    pub(super) static DRAWING: Cell<Option<[*mut c_void; 3]>> = const { Cell::new(None) };
    /// The view that the page is in.
    static VIEW: Cell<Option<ViewId>> = const { Cell::new(None) };
    /// The tabs over the details, until what goes before them is there.
    static HELD: Cell<Option<Div>> = const { Cell::new(None) };
}

pub(crate) static PATCH: Patch<Requests> = Patch {
    name: "The layout of requests",
    find: |discord| requests(discord.index),
    replacement: &[
        function(|found| found.page, &PAGE, page_detour),
        call(|found| found.switch, &SWITCH, switch_detour),
        call(|found| found.list, &LIST, list_detour),
        call(|found| found.details, &DETAILS, details_detour),
        call(|found| found.tall, &TALL, tall_detour),
        call(|found| found.wide, &WIDE, wide_detour),
        call(|found| found.bar[0], &TABS, tabs_detour),
        call(|found| found.bar[1], &CLOSE, close_detour),
        keep(|found| found.clip, &CLIP),
    ],
    ..Patch::BASE
};

/// Draws the page again.
pub(super) fn again(app: &App) {
    if let Some(view) = VIEW.get() {
        app.redraw_view(view);
    }
}

/// `div`, with what does not fit in it out of sight, if that can be had.
pub(super) fn clipped(mut div: Div) -> Div {
    let Some(clip) = CLIP.get() else {
        return div;
    };
    let mut out = Div::room();
    // SAFETY: Discord's own builder, which takes what is ours.
    unsafe { clip(&raw mut out, &raw mut div) };
    out
}

unsafe extern "C" fn page_detour(
    out: *mut Div,
    page: *mut c_void,
    window: *mut c_void,
    context: *mut c_void,
) -> *mut Div {
    if enabled() {
        // SAFETY: the live ones that the page is about to be drawn with.
        unsafe {
            VIEW.set(messages::current_view(window.cast()));
            noise::prepare(page, context);
        }
    }
    DRAWING.set(enabled().then_some([page, window, context]));
    let drawn = unsafe { PAGE.wait()(out, page, window, context) };
    DRAWING.set(None);
    drawn
}

/// It takes as much room as there is, so it gets a box that has little.
unsafe extern "C" fn switch_detour(
    out: *mut Div,
    toolbar: *mut Div,
    switch: *mut c_void,
) -> *mut Div {
    const WIDE: f32 = 12.0;
    let add = SWITCH.wait();
    let narrow = DRAWING.get().and_then(|_| {
        ui::row(|pen| {
            pen.wide(WIDE);
            pen.no_shrink();
        })
    });
    // SAFETY: Discord's own, which are given away. `out` is room for the toolbar.
    unsafe {
        let Some(mut narrow) = narrow else {
            return add(out, toolbar, switch);
        };
        let mut boxed = Div::room();
        add(&raw mut boxed, &raw mut narrow, switch);
        ui::add(out, toolbar, boxed)
    }
}

/// Has the list and the details share a row, for which the details are made first.
unsafe extern "C" fn list_detour(out: *mut Div, page: *mut Div, list: *mut c_void) -> *mut Div {
    let row = DRAWING.get().and_then(|drawing| {
        let row = ui::row(|pen| {
            pen.full_width();
            pen.share();
            pen.least_height(0.0);
        })?;
        // It would be no narrower than its columns, and the details out of sight.
        let left = ui::row(|pen| pen.share())?;
        Some((drawing, row, left))
    });
    // SAFETY: Discord's own, which are given away. The page is drawn with these, and nothing
    // else is while this is.
    unsafe {
        let Some(([state, window, context], mut row, mut left)) = row else {
            return LIST.wait()(out, page, list);
        };
        ui::push_child(&mut left, &mut *list.cast::<AnyElement>());
        let mut clipped = Div::room();
        CLIP.wait()(&raw mut clipped, &raw mut left);
        let mut both = Div::room();
        ui::add(&raw mut both, &raw mut row, clipped);
        let mut details = AnyElement::empty();
        details::select(state);
        DETAILS.wait()(&raw mut details, state, window, context);
        columns::narrow(!details.is_empty());
        if !details.is_empty() {
            ui::push_child(&mut both, &mut details);
        }
        ui::add(out, page, both)
    }
}

/// They are next to the list already.
unsafe extern "C" fn details_detour(
    out: *mut AnyElement,
    page: *mut c_void,
    window: *mut c_void,
    context: *mut c_void,
) -> *mut AnyElement {
    if DRAWING.get().is_none() {
        return unsafe { DETAILS.wait()(out, page, window, context) };
    }
    // SAFETY: room for one, or for none as here.
    unsafe { out.write(AnyElement::empty()) };
    out
}

unsafe extern "C" fn tall_detour(out: *mut Div, details: *mut Div, length: u64) -> *mut Div {
    /// All of the page, as one of Discord's lengths.
    const FULL: u64 = 0x3F80_0000_0000_0002;
    let length = if DRAWING.get().is_some() {
        FULL
    } else {
        length
    };
    unsafe { TALL.wait()(out, details, length) }
}

unsafe extern "C" fn wide_detour(out: *mut Div, details: *mut Div) -> *mut Div {
    const HALF: u64 = 0x3F00_0000_0000_0002;
    unsafe {
        WIDE.wait()(out, details);
        if DRAWING.get().is_some() {
            ui::restyle(out, |pen| {
                pen.width(HALF);
                pen.outline_left();
            });
        }
    }
    out
}

/// Keeps the tabs for later, and puts an empty box in their place.
unsafe extern "C" fn tabs_detour(out: *mut Div, bar: *mut Div, tabs: *mut c_void) -> *mut Div {
    let empty = DRAWING.get().and_then(|_| ui::row(|pen| pen.gone()));
    unsafe {
        let Some(mut empty) = empty else {
            return TABS.wait()(out, bar, tabs);
        };
        // SAFETY: Discord's own box, in more room than it takes, which is given away.
        HELD.set(Some(tabs.cast::<Div>().read()));
        TABS.wait()(out, bar, (&raw mut empty).cast())
    }
}

unsafe extern "C" fn close_detour(out: *mut Div, bar: *mut Div, button: *mut c_void) -> *mut Div {
    unsafe {
        let Some(mut tabs) = HELD.take() else {
            return CLOSE.wait()(out, bar, button);
        };
        let mut first = Div::room();
        CLOSE.wait()(&raw mut first, bar, button);
        // SAFETY: what the page is being drawn with.
        let tools = DRAWING
            .get()
            .and_then(|[_, window, context]| details::tools(window, context));
        let (Some(tools), Some(mut both)) = (tools, ui::full_column()) else {
            return TABS.wait()(out, &raw mut first, (&raw mut tabs).cast());
        };
        // There is no room for more next to the tabs, so it goes below.
        ui::restyle(&raw mut both, |pen| pen.no_shrink());
        let (mut above, mut half) = (Div::room(), Div::room());
        TABS.wait()(&raw mut above, &raw mut first, (&raw mut tabs).cast());
        ui::add(&raw mut half, &raw mut both, above);
        ui::add(out, &raw mut half, tools)
    }
}
