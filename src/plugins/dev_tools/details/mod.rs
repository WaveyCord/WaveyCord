//! The details of a request as they were, in place of what the recorder keeps of them: all
//! headers, JSON to open and close, and what copies the request.
pub(super) mod json;
mod tree;
mod view;

use super::{
    copy::copy,
    find::{Details, details},
    originals::{self, Key, Original, secrets},
    requests::{again, let_go},
};
use crate::{
    engine::patch::{Patch, call},
    style::ALIGN_CENTER,
    ui::{
        self, AnyElement, Div, SharedString,
        kit::{self, Choice, Page},
    },
};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    sync::OnceLock,
    time::{Duration, Instant},
};

type HeadersFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *const u8, usize) -> *mut c_void;
type AddFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut c_void) -> *mut Div;
type BodyFn = unsafe extern "C" fn(
    *mut AnyElement,
    *mut c_void,
    *mut SharedString,
    u32,
    *mut c_void,
) -> *mut AnyElement;

const ANSWER: usize = 0;
const REQUEST: usize = 1;

static HEADERS: [OnceLock<HeadersFn>; 2] = [const { OnceLock::new() }; 2];
static ADDED: [OnceLock<AddFn>; 2] = [const { OnceLock::new() }; 2];
static BODIES: [OnceLock<BodyFn>; 2] = [const { OnceLock::new() }; 2];

thread_local! {
    static SELECTED: RefCell<Option<(Key, Original)>> = const { RefCell::new(None) };
    /// Our list of headers, until it goes where Discord's would.
    static HELD: Cell<Option<Div>> = const { Cell::new(None) };
    /// What was copied last, and when.
    static COPIED: Cell<Option<(&'static str, Instant)>> = const { Cell::new(None) };
}

pub(crate) static PATCH: Patch<Details> = Patch {
    name: "The details of requests as they are",
    find: |discord| details(discord.index),
    replacement: &[
        call(
            |found| found.headers[ANSWER],
            &HEADERS[ANSWER],
            headers_detour::<ANSWER>,
        ),
        call(
            |found| found.headers[REQUEST],
            &HEADERS[REQUEST],
            headers_detour::<REQUEST>,
        ),
        call(
            |found| found.added[ANSWER],
            &ADDED[ANSWER],
            added_detour::<ANSWER>,
        ),
        call(
            |found| found.added[REQUEST],
            &ADDED[REQUEST],
            added_detour::<REQUEST>,
        ),
        call(
            |found| found.bodies[ANSWER],
            &BODIES[ANSWER],
            body_detour::<ANSWER>,
        ),
        call(
            |found| found.bodies[REQUEST],
            &BODIES[REQUEST],
            body_detour::<REQUEST>,
        ),
    ],
    ..Patch::BASE
};

/// Has what is drawn next be of the request that `page` has selected.
///
/// # Safety
/// The page is live.
pub(super) unsafe fn select(page: *const c_void) {
    let key = unsafe { originals::selected(page) };
    let one = key.and_then(|key| Some((key, originals::get(key)?)));
    SELECTED.set(one);
}

unsafe extern "C" fn headers_detour<const OF: usize>(
    out: *mut c_void,
    context: *mut c_void,
    headers: *const u8,
    length: usize,
) -> *mut c_void {
    let ours = SELECTED.with_borrow(|one| {
        let (_, one) = one.as_ref()?;
        view::headers(if OF == ANSWER {
            &one.answered
        } else {
            &one.asked
        })
    });
    if ours.is_none() {
        return unsafe { HEADERS[OF].wait()(out, context, headers, length) };
    }
    // Discord's is of a kind of its own, so there is none: all it does with that is to add it.
    HELD.set(ours);
    out
}

unsafe extern "C" fn added_detour<const OF: usize>(
    out: *mut Div,
    parent: *mut Div,
    list: *mut c_void,
) -> *mut Div {
    unsafe {
        match HELD.take() {
            // SAFETY: the box is given away, and the list was never made.
            Some(ours) => ui::add(out, parent, ours),
            None => ADDED[OF].wait()(out, parent, list),
        }
    }
}

unsafe extern "C" fn body_detour<const OF: usize>(
    out: *mut AnyElement,
    page: *mut c_void,
    text: *mut SharedString,
    more: u32,
    context: *mut c_void,
) -> *mut AnyElement {
    const NONE: u8 = 0xFF;
    let ours = SELECTED.with_borrow(|one| {
        let (key, one) = one.as_ref()?;
        let body = if OF == ANSWER {
            &one.response
        } else {
            &one.request
        };
        ui::any(view::body((*key, OF), body.as_ref()?)?)
    });
    unsafe {
        let Some(ours) = ours else {
            return BODIES[OF].wait()(out, page, text, more, context);
        };
        // SAFETY: it was given away, if there is one. There is room for an element.
        if (*text).tag != NONE {
            let_go(text.read());
        }
        out.write(ours);
    }
    out
}

/// What goes next to the tabs over the details.
///
/// # Safety
/// `window` and `context` are those that the page is drawn with.
pub(super) unsafe fn tools(window: *mut c_void, context: *mut c_void) -> Option<Div> {
    SELECTED.with_borrow(|one| one.as_ref().map(drop))?;
    // SAFETY: a context starts with the app.
    let app = unsafe { context.cast::<*mut c_void>().read() };
    let draw = |page: &mut Page| {
        let Some(mut tools) = ui::row(|pen| {
            pen.full_width();
            pen.no_shrink();
            pen.align_items(ALIGN_CENTER);
            pen.gap(0.25);
            pen.padding_left(0.5);
            pen.padding_bottom(0.25);
        }) else {
            return;
        };
        let label = if secrets::shown() {
            "Hide private values"
        } else {
            "Show private values"
        };
        let show = page.small(Choice::new("show", label, secrets::shown(), |app| {
            secrets::turn();
            again(app);
        }));
        let copies = [
            copies(page, "Copy as cURL", originals::curl),
            copies(page, "Copy as fetch", originals::fetch),
        ];
        tools = super::parts::filled(tools, std::iter::once(show).chain(copies));
        page.whole(tools);
    };
    unsafe { kit::page("request", window, app, &draw) }
}

/// A button that copies what `write` makes of the request, and says so for a moment.
fn copies(
    page: &mut Page,
    label: &'static str,
    write: fn(&Original, bool) -> String,
) -> Option<Div> {
    const MOMENT: Duration = Duration::from_millis(1200);
    let copied = COPIED
        .get()
        .is_some_and(|(what, when)| what == label && when.elapsed() < MOMENT);
    if copied {
        page.changing();
    }
    // About as wide, so that nothing next to it moves.
    let says = if copied {
        label.replacen("Copy", "Copied", 1)
    } else {
        label.to_owned()
    };
    page.small(Choice::new(label, &says, false, move |app| {
        let text = SELECTED.with_borrow(|one| Some(write(&one.as_ref()?.1, secrets::shown())));
        if let Some(text) = text {
            copy(&text, app);
            COPIED.set(Some((label, Instant::now())));
            again(app);
        }
    }))
}
