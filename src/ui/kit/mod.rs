//! What a plugin's own settings are put together with, all of it Discord's.
mod page;
mod select;

use super::{
    boxes::{AnyElement, Div, column, styled},
    buttons::icon,
    handlers::{ACTION_PRESS, Handler, listen},
    page::redraw,
    symbols::SYMBOLS,
};
use crate::{
    api::{App, messages},
    plugins::PLUGINS,
};
pub use page::{Choice, Page};
pub use select::select;
use std::{cell::RefCell, collections::HashMap, ffi::c_void, rc::Rc};

/// What a button or a press does.
pub type Run = Rc<dyn Fn(&App)>;

thread_local! {
    /// Where each action is in the next, by its name.
    static NAMES: RefCell<HashMap<String, usize>> = RefCell::default();
    static ACTIONS: RefCell<Vec<(Run, &'static Handler)>> = const { RefCell::new(Vec::new()) };
    /// What each field on the page last said.
    pub(super) static TYPED: RefCell<HashMap<String, String>> = RefCell::default();
    /// What is open.
    static OPENED: RefCell<Option<Rc<Sheet>>> = const { RefCell::new(None) };
}

/// Keeps `run` as the action `name` from now on, and gives its place.
pub fn action(name: &str, run: Run) -> usize {
    ACTIONS.with_borrow_mut(|actions| {
        NAMES.with_borrow_mut(|names| {
            if let Some(&at) = names.get(name) {
                actions[at].0 = run;
                return at;
            }
            let at = actions.len();
            let handler = Box::leak(Box::new(Handler::with_value([clicked; 3], at)));
            actions.push((run, handler));
            names.insert(name.to_owned(), at);
            at
        })
    })
}

pub(in crate::ui) fn handler(at: usize) -> &'static Handler {
    ACTIONS.with_borrow(|actions| actions[at].1)
}

/// Does the action at `at`, then draws our page again.
///
/// # Safety
/// `app` is the live app GPUI hands a listener.
pub(super) unsafe fn run(at: usize, app: *mut c_void) {
    let run = ACTIONS.with_borrow(|actions| actions.get(at).map(|(run, _)| run.clone()));
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Some(run) = run {
            run(&unsafe { App::new(app) });
        }
    }));
    unsafe { redraw(app) };
}

/// `call(self, event, window, app)` of a button, whose action's place is at `self`.
unsafe extern "C" fn clicked(
    at: *const c_void,
    _event: *mut c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    unsafe { run(at.cast::<usize>().read(), app) };
}

/// Something to open in Discord's own modal, over all else.
pub struct Sheet {
    /// Tells what is on it from what is on others.
    pub name: &'static str,
    pub title: &'static str,
    /// What it is about, or nothing.
    pub about: &'static str,
    pub draw: Rc<dyn Fn(&mut Page)>,
}

/// Opens the settings of the plugin `name`.
pub fn open(name: &str, app: &App) {
    let found = PLUGINS.iter().find(|plugin| plugin.name == name);
    if let Some((plugin, draw)) = found.and_then(|plugin| Some((plugin, plugin.page?))) {
        let sheet = Sheet {
            name: plugin.name,
            title: plugin.name,
            about: plugin.description,
            draw: Rc::new(draw),
        };
        show(sheet, app);
    }
}

pub fn show(sheet: Sheet, app: &App) {
    TYPED.with_borrow_mut(HashMap::clear);
    OPENED.set(Some(Rc::new(sheet)));
    unsafe { redraw(app.as_ptr()) };
}

/// Closes what is open, and tells whether something was.
pub fn close() -> bool {
    OPENED.take().is_some()
}

/// What is open, and all that is on it.
///
/// # Safety
/// `window` and `app` are the live ones of the current render.
pub unsafe fn opened(window: *mut c_void, app: *mut c_void) -> Option<(Rc<Sheet>, Div)> {
    let sheet = OPENED.with_borrow(Clone::clone)?;
    let page = unsafe { page(sheet.name, window, app, &*sheet.draw) }?;
    Some((sheet, page))
}

/// What `draw` puts on a page, for wherever Discord has room for one. `name` tells what is
/// on it from what is on others.
///
/// # Safety
/// `window` and `app` are the live ones of the current render.
pub unsafe fn page(
    name: &'static str,
    window: *mut c_void,
    app: *mut c_void,
    draw: &dyn Fn(&mut Page),
) -> Option<Div> {
    let symbols = SYMBOLS.get()?;
    let style = symbols.style.as_ref()?;
    let mut page = Page {
        symbols,
        style,
        root: Some(styled(style, column(symbols), |pen| {
            pen.shrinkable();
            pen.gap(1.5);
        })),
        name,
        changing: false,
        window,
        app,
    };
    draw(&mut page);
    if page.changing {
        unsafe { messages::next_frame(window, app) };
    }
    page.root
}

/// Has a press on `div` run something. `name` tells it from others.
pub fn pressable(name: &str, div: Div, run: impl Fn(&App) + 'static) -> Div {
    let Some(symbols) = SYMBOLS.get() else {
        return div;
    };
    let at = action(name, Rc::new(run));
    listen(symbols, div, at + 1, &ACTION_PRESS)
}

/// A Mana icon in `color`, as `0xRRGGBBAA`, and `size` pixels large.
pub fn small_icon(name: &str, size: f32, color: u32) -> Option<AnyElement> {
    icon(SYMBOLS.get()?, name, size, color)
}
