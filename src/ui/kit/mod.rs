//! What a plugin's own settings are put together with, all of it Discord's.
mod select;

use super::{
    boxes::{AnyElement, Div, column, element, painted, push, push_child, styled},
    buttons::{Look, button, dressed, holding, switch},
    handlers::{ACTION_PRESS, Handler, listen},
    page::redraw,
    strings::keep,
    symbols::SYMBOLS,
    wording::words,
};
use crate::{
    api::{App, messages, modal},
    engine::find::ui::Ui as Symbols,
    plugins::{PLUGINS, Plugin},
    style::{ALIGN_CENTER, Style},
};
pub use select::select;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ffi::c_void,
    rc::Rc,
};

/// What a button or a press does.
pub type Run = Rc<dyn Fn(&App)>;

thread_local! {
    /// Where each action is in the next, by its name.
    static NAMES: RefCell<HashMap<String, usize>> = RefCell::default();
    static ACTIONS: RefCell<Vec<(Run, &'static Handler)>> = const { RefCell::new(Vec::new()) };
    /// What each field on the page last said.
    static TYPED: RefCell<HashMap<String, String>> = RefCell::default();
    /// The plugin whose settings are open.
    static OPENED: Cell<Option<&'static Plugin>> = const { Cell::new(None) };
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

pub(super) fn handler(at: usize) -> &'static Handler {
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

/// Opens the settings of the plugin `name`, over the list.
pub fn open(name: &str) {
    TYPED.with_borrow_mut(HashMap::clear);
    OPENED.set(PLUGINS.iter().find(|plugin| plugin.name == name));
}

/// Closes them again, and tells whether they were open.
pub fn close() -> bool {
    OPENED.take().is_some()
}

/// The plugin whose settings are open, and those.
///
/// # Safety
/// `window` and `app` are the live ones of the current render.
pub unsafe fn opened(window: *mut c_void, app: *mut c_void) -> Option<(&'static Plugin, Div)> {
    let plugin = OPENED.get()?;
    let draw = plugin.page?;
    let symbols = SYMBOLS.get()?;
    let style = symbols.style.as_ref()?;
    let mut page = Page {
        symbols,
        style,
        root: Some(styled(style, column(symbols), |pen| {
            pen.shrinkable();
            pen.gap(1.5);
        })),
        name: plugin.name,
        changing: false,
        window,
        app,
    };
    draw(&mut page);
    if page.changing {
        unsafe { messages::next_frame(window, app) };
    }
    Some((plugin, page.root?))
}

/// One of a row of buttons.
pub struct Choice {
    name: String,
    label: String,
    chosen: bool,
    run: Run,
}

impl Choice {
    /// `name` tells it from the page's other buttons.
    pub fn new(name: &str, label: &str, chosen: bool, run: impl Fn(&App) + 'static) -> Self {
        Self {
            name: name.to_owned(),
            label: label.to_owned(),
            chosen,
            run: Rc::new(run),
        }
    }
}

pub struct Page<'a> {
    symbols: &'a Symbols,
    style: &'a Style,
    root: Option<Div>,
    name: &'static str,
    changing: bool,
    window: *mut c_void,
    app: *mut c_void,
}

impl Page<'_> {
    fn add(&mut self, div: Div) {
        if let Some(root) = self.root.take() {
            self.root = Some(push(self.symbols, root, div));
        }
    }

    pub fn heading(&mut self, text: &str) {
        self.add(words(self.symbols, true, keep(text)));
    }

    pub fn line(&mut self, text: &str) {
        self.add(words(self.symbols, false, keep(text)));
    }

    /// Has the page draw again and again, as something on it is about to change.
    pub fn changing(&mut self) {
        self.changing = true;
    }

    fn button(&self, choice: Choice) -> Option<Div> {
        let id = keep(&format!("waveycord-{}-{}", self.name, choice.name));
        let button = button(id, keep(&choice.label), handler(action(id, choice.run)))?;
        let look = if choice.chosen {
            Look::Primary
        } else {
            Look::Secondary
        };
        let button = match self.symbols.controls.as_ref()?.looks.as_ref() {
            Some(looks) => dressed(looks, button, look),
            None => button,
        };
        holding(self.symbols, self.style, button)
    }

    /// Buttons side by side, the chosen ones filled.
    pub fn buttons(&mut self, choices: Vec<Choice>) {
        /// As many as fit next to each other.
        const ACROSS: usize = 3;
        let mut choices = choices.into_iter().peekable();
        while choices.peek().is_some() {
            let mut row = styled(self.style, element(self.symbols), |pen| pen.gap(0.5));
            for choice in choices.by_ref().take(ACROSS) {
                if let Some(button) = self.button(choice) {
                    row = push(self.symbols, row, button);
                }
            }
            self.add(row);
        }
    }

    /// A title right over what it is about, if there is anything to say.
    fn about(&self, title: &str, about: &str) -> Div {
        let mut texts = styled(self.style, column(self.symbols), |pen| pen.gap(0.25));
        texts = push(self.symbols, texts, words(self.symbols, true, keep(title)));
        if about.is_empty() {
            return texts;
        }
        push(self.symbols, texts, words(self.symbols, false, keep(about)))
    }

    /// An element under a title and what it is about, if there is anything to say.
    fn titled(&mut self, title: &str, about: &str, mut control: AnyElement) {
        let mut group = styled(self.style, column(self.symbols), |pen| {
            pen.gap(0.5);
            pen.shrinkable();
        });
        group = push(self.symbols, group, self.about(title, about));
        push_child(&mut group, &mut control);
        self.add(group);
    }

    /// Discord's dropdown, by value and label.
    pub fn select<V: AsRef<str>, L: AsRef<str>>(
        &mut self,
        name: &str,
        title: &str,
        about: &str,
        options: &[(V, L)],
        chosen: &str,
        pick: impl Fn(&str, &App) + 'static,
    ) {
        let id = format!("waveycord-{}-{name}", self.name);
        if let Some(select) = select(&id, options, chosen, Rc::new(pick)) {
            self.titled(title, about, select);
        }
    }

    /// Discord's text field, which starts with `value`. What is typed goes to
    /// `take` as it changes.
    pub fn field(
        &mut self,
        name: &str,
        title: &str,
        about: &str,
        value: &str,
        take: impl FnOnce(&str),
    ) {
        let id = format!("{}-{name}", self.name);
        // SAFETY: the live window and app of the render this page is for.
        let field = unsafe {
            // What was typed the last time the page was open may be a key.
            if !TYPED.with_borrow(|known| known.contains_key(&id)) {
                modal::refill(&id, value, self.app);
            }
            modal::kept_field(&id, value, self.window, self.app)
        };
        let Some((field, typed)) = field else {
            return;
        };
        let before = TYPED.with_borrow_mut(|known| known.insert(id, typed.clone()));
        if before.is_some_and(|before| before != typed) {
            take(typed.trim());
        }
        self.titled(title, about, field);
    }

    /// Discord's switch beside its title and what it is about.
    pub fn toggle(
        &mut self,
        name: &str,
        title: &str,
        about: &str,
        on: bool,
        flip: impl Fn(&App) + 'static,
    ) {
        let id = keep(&format!("waveycord-{}-{name}", self.name));
        let mut texts = styled(self.style, column(self.symbols), |pen| pen.share());
        texts = push(self.symbols, texts, self.about(title, about));
        let control = switch(self.symbols, self.style, id, on, false);
        let at = action(id, Rc::new(flip));
        let control = listen(self.symbols, control, at + 1, &ACTION_PRESS);
        let mut row = styled(self.style, element(self.symbols), |pen| {
            pen.gap(1.0);
            pen.align_items(ALIGN_CENTER);
        });
        row = push(self.symbols, row, texts);
        row = push(self.symbols, row, control);
        self.add(row);
    }

    /// A thin line across.
    pub fn divider(&mut self) {
        if let Some(paint) = &self.symbols.paint {
            let line = styled(self.style, element(self.symbols), |pen| pen.outline(false));
            self.add(painted(paint.border, line, paint.outline));
        }
    }
}
