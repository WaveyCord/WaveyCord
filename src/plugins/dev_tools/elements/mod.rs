//! A page of all elements of Discord's window, in the room of a page nobody needs.
mod highlight;
mod pick;
mod tree;

use super::{
    find::{Elements, SHARED, elements},
    patch::enabled,
    tabs::TAB,
};
use crate::{
    api::{
        App,
        http::memory::{Buffer, HEAP},
        messages::{self, ViewId},
    },
    engine::patch::{Patch, function, keep},
    ui::{
        self, Div, SharedString,
        kit::{self, Branch, Choice, Page},
    },
};
pub(super) use highlight::PATCH as MARKS;
pub(super) use pick::PATCH as PICKS;
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    ffi::c_void,
    ptr,
    rc::Rc,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use tree::{Line, Tree};

type PanelFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> *mut c_void;
type PageFn = unsafe extern "C" fn(*mut Div, *const c_void) -> *mut Div;
type NameFn = unsafe extern "C" fn(*mut SharedString, u8) -> *mut SharedString;
type LeftFn = unsafe extern "C" fn(*mut c_void) -> u64;
type WriteFn = unsafe extern "C" fn(*mut Buffer, *const u8) -> *mut Buffer;

static FOUND: OnceLock<Elements> = OnceLock::new();
static PANEL: OnceLock<PanelFn> = OnceLock::new();
static PAGE: OnceLock<PageFn> = OnceLock::new();
static NAME: OnceLock<NameFn> = OnceLock::new();
static LEFT: OnceLock<LeftFn> = OnceLock::new();
static WRITE: OnceLock<WriteFn> = OnceLock::new();

#[derive(Default)]
struct State {
    tree: Tree,
    /// Those that are not as open or closed as they would be.
    turned: HashSet<String>,
    chosen: Option<String>,
    search: String,
    /// The view the page is in, to draw it again.
    view: Option<ViewId>,
}

thread_local! {
    /// The window and the app the tools were last drawn with. The page is drawn after the
    /// rest of them, and again without it.
    static DRAWING: Cell<Option<[*mut c_void; 2]>> = const { Cell::new(None) };
    /// Discord's window, which goes no earlier than that of the tools.
    static WINDOW: Cell<*const u8> = const { Cell::new(ptr::null()) };
    /// Whether it was us who had its elements known.
    static ASKED: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<State> = RefCell::default();
}

pub(crate) static PATCH: Patch<Elements> = Patch {
    name: "The page of elements",
    find: |discord| elements(discord.index),
    replacement: &[
        function(|found| found.panel, &PANEL, panel_detour),
        function(|found| found.page, &PAGE, page_detour),
        function(|found| found.names, &NAME, name_detour),
        keep(|found| found.write, &WRITE),
        keep(|found| found.left, &LEFT),
    ],
    ready: |found| {
        let _ = FOUND.set(found);
        Ok(())
    },
    ..Patch::BASE
};

/// The number of its tab, if there is one.
pub(super) fn tab() -> Option<u8> {
    FOUND.get().map(|found| found.tab)
}

/// Notes Discord's window, from which the tools are opened.
pub(super) fn note(window: *const u8) {
    WINDOW.set(window);
}

unsafe extern "C" fn name_detour(out: *mut SharedString, tab: u8) -> *mut SharedString {
    if Some(tab) == self::tab() && enabled() {
        // SAFETY: room for a name, which is a `SharedString`.
        unsafe { out.write(SharedString::new("Elements")) };
        return out;
    }
    unsafe { NAME.wait()(out, tab) }
}

unsafe extern "C" fn panel_detour(
    out: *mut c_void,
    state: *mut c_void,
    window: *mut c_void,
    app: *mut c_void,
) -> *mut c_void {
    if WINDOW.get().is_null() {
        WINDOW.set(window.cast());
    }
    DRAWING.set(Some([window, app]));
    if ASKED.get()
        && let Some(left) = LEFT.get()
        // SAFETY: the live app, and Discord's window, on its thread.
        && Some((unsafe { left(app) } >> TAB) as u8) != tab()
    {
        unsafe { ask(false) };
    }
    unsafe { PANEL.wait()(out, state, window, app) }
}

unsafe extern "C" fn page_detour(out: *mut Div, state: *const c_void) -> *mut Div {
    if enabled()
        && let Some([window, app]) = DRAWING.get()
    {
        let ours = std::panic::catch_unwind(|| unsafe {
            STATE.with_borrow_mut(|state| state.view = messages::current_view(window.cast()));
            read(app);
            kit::page("elements", window, app, &draw)
        });
        if let Ok(Some(ours)) = ours {
            // SAFETY: room for the page, which is a `Div`.
            if unsafe { ui::place(out, ours) } {
                return out;
            }
        }
    }
    unsafe { PAGE.wait()(out, state) }
}

/// Whether the tools are there, in a window of their own or Discord's, with our page open.
unsafe fn shows(app: *mut c_void) -> bool {
    let Some(left) = LEFT.get() else {
        return false;
    };
    /// Above the tab is whether they are open in Discord's window.
    const OPEN: u32 = TAB + 8;
    // SAFETY: the live app, on its thread.
    let (left, own) = unsafe { (left(app), super::window::shown(app)) };
    let open = own || (left >> OPEN) as u8 == 1;
    enabled() && open && Some((left >> TAB) as u8) == tab()
}

/// Has the elements of Discord's window known from its next frame on, or no longer. They
/// only are for screen readers otherwise. One that is there is left alone.
unsafe fn ask(known: bool) {
    let (Some(found), window) = (FOUND.get(), WINDOW.get()) else {
        return;
    };
    // SAFETY: the live window's flag, which it shares with what listens for readers.
    let reader = unsafe {
        let shared = window.add(found.reader).cast::<*const u8>().read();
        &*shared.add(SHARED).cast::<AtomicBool>()
    };
    if reader.swap(known, Ordering::AcqRel) != known {
        ASKED.set(known);
    }
}

/// Reads the elements anew, as of when Discord's window was last drawn.
unsafe fn read(app: *mut c_void) {
    let (Some(write), Some(heap)) = (WRITE.get(), HEAP.get()) else {
        return;
    };
    // SAFETY: the live window. What is written is a `String`, or there is none.
    let written = unsafe {
        ask(true);
        // They are known once the window is drawn, which may not happen by itself.
        if STATE.with_borrow(|state| state.tree.count() == 0) {
            highlight::refresh(app);
        }
        let mut out = Buffer {
            capacity: usize::MAX,
            start: ptr::null_mut(),
            length: 0,
        };
        write(&mut out, WINDOW.get());
        if out.capacity > isize::MAX as usize {
            return;
        }
        let written = std::slice::from_raw_parts(out.start, out.length).to_vec();
        out.release(heap);
        written
    };
    if let Some(tree) = Tree::read(&written) {
        STATE.with_borrow_mut(|state| state.tree = tree);
    }
}

fn draw(page: &mut Page) {
    /// Far more than fit, and few enough to draw at once.
    const MOST: usize = 400;
    let search = STATE.with_borrow(|state| state.search.clone());
    page.field("search", "Search", "A role or a label", &search, |typed| {
        STATE.with_borrow_mut(|state| typed.clone_into(&mut state.search));
    });
    let (lines, chosen, details, count) = STATE.with_borrow(|state| {
        let lines = if state.search.is_empty() {
            state.tree.lines(&state.turned)
        } else {
            state.tree.matching(&state.search)
        };
        let details = state.chosen.as_ref();
        let details = details.and_then(|id| state.tree.details(id));
        (lines, state.chosen.clone(), details, state.tree.count())
    });
    if count == 0 {
        page.line("Reading the elements of Discord's window…");
        page.changing();
        return;
    }
    let mut buttons = vec![Choice::new("refresh", "Refresh", false, |app| {
        mark(app);
        again(app);
    })];
    if let Some(picking) = pick::picking() {
        buttons.push(Choice::new("pick", "Pick an element", picking, |app| {
            pick::turn(app);
            again(app);
        }));
    }
    page.buttons(buttons);
    if let Some((element, details)) = details {
        page.divider();
        page.heading(&element);
        page.line(&details.join("  ·  "));
        page.divider();
    }
    let left = lines.len().saturating_sub(MOST);
    let branches = lines.into_iter().take(MOST).map(|line| {
        let Line {
            id,
            depth,
            open,
            text,
        } = line;
        Branch {
            name: id.clone(),
            depth,
            open,
            text,
            chosen: chosen.as_ref() == Some(&id),
            run: Rc::new(move |app: &App| press(&id, app)),
        }
    });
    page.tree(branches.collect());
    if left > 0 {
        page.line(&format!("{left} more: close some, or search."));
    }
}

/// Selects an element, and opens or closes it.
fn press(id: &str, app: &App) {
    STATE.with_borrow_mut(|state| {
        if !state.turned.remove(id) {
            state.turned.insert(id.to_owned());
        }
        state.chosen = Some(id.to_owned());
    });
    mark(app);
    again(app);
}

/// Marks the selected element on the window, where it is by now.
fn mark(app: &App) {
    let chosen = STATE.with_borrow(|state| {
        let chosen = state.chosen.clone()?;
        let (element, _) = state.tree.details(&chosen)?;
        Some((chosen, element))
    });
    if let Some((id, element)) = chosen {
        // SAFETY: the live app, for the length of a click.
        unsafe { highlight::mark(&id, &element, app.as_ptr()) };
    }
}

/// Draws the page again, and the window, for what is on it by then.
fn again(app: &App) {
    // SAFETY: the live app, for the length of a click.
    unsafe { highlight::refresh(app.as_ptr()) };
    if let Some(view) = STATE.with_borrow(|state| state.view) {
        app.redraw_view(view);
    }
}
