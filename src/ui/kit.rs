//! What a plugin's own settings page is put together with, all of it Discord's.
use super::{
    boxes::{AnyElement, Div, column, element, painted, push, push_child, styled},
    buttons::{Look, button, dressed, holding, switch},
    handlers::{ACTION_PRESS, Handler, listen},
    page::{PAGE, redraw},
    strings::{SharedString, keep},
    symbols::SELECT,
    wording::words,
};
use crate::api::http::memory::HEAP;
use crate::{
    api::{
        App, messages,
        modal::{self, Closer},
    },
    engine::find::ui::{self as layout, Ui as Symbols},
    plugins::{PLUGINS, Plugin},
    style::{ALIGN_CENTER, Style},
};
use std::{cell::Cell, ffi::c_void, rc::Rc};
use std::{cell::RefCell, collections::HashMap};

/// What a button or a press does.
pub type Run = Rc<dyn Fn(&App)>;

thread_local! {
    /// Where each action is in the next, by its name.
    static NAMES: RefCell<HashMap<String, usize>> = RefCell::default();
    static ACTIONS: RefCell<Vec<(Run, &'static Handler)>> = const { RefCell::new(Vec::new()) };
    /// Each dropdown's name, and what a choice of it does.
    static PICKS: RefCell<Vec<(&'static str, Take, &'static Handler)>> =
        const { RefCell::new(Vec::new()) };
    /// What each field on the page last said.
    static TYPED: RefCell<HashMap<String, String>> = RefCell::default();
    /// The plugin whose page is open.
    static OPENED: Cell<Option<&'static Plugin>> = const { Cell::new(None) };
}

/// Has Escape go back to the plugins, as the button does.
static LEAVE: Closer = Closer::new("waveycord-plugin", leave);

unsafe extern "C" fn leave(_data: *const c_void, _window: *mut c_void, app: *mut c_void) {
    OPENED.set(None);
    unsafe { redraw(app) };
}

/// What a choice or a text does.
pub type Take = Rc<dyn Fn(&str, &App)>;

/// Discord's dropdown named `name`, of `options` by value and label, with `chosen`
/// in it. What is picked goes to `take`, after which our page draws again.
pub fn select<V: AsRef<str>, L: AsRef<str>>(
    name: &str,
    options: &[(V, L)],
    chosen: &str,
    take: Take,
) -> Option<AnyElement> {
    type Step<T> = unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut T) -> *mut Scratch;
    /// `Option<SharedString>` without one.
    const NO_TEXT: u8 = 0xFF;
    let found = SELECT.get()?;
    let heap = HEAP.get()?;
    let id = keep(name);
    let at = PICKS.with_borrow_mut(|picks| {
        if let Some(at) = picks.iter().position(|(known, ..)| *known == id) {
            picks[at].1 = take;
            return at;
        }
        let at = picks.len();
        let handler = Box::leak(Box::new(Handler::with_value([picked; 3], at)));
        picks.push((id, take, handler));
        at
    });
    let handler = PICKS.with_borrow(|picks| picks[at].2);
    let (mut first, mut second) = (Scratch::new(), Scratch::new());
    let mut element = AnyElement::empty();
    // SAFETY: Discord's own builders in the order it calls them, each moving what it
    // is given into a buffer larger than its type. The list comes from the allocator
    // that Discord frees it with, and holds as many options as it says.
    unsafe {
        let list = heap.room::<u64>(options.len() * found.option_size / size_of::<u64>());
        let option: unsafe extern "C" fn(
            *mut c_void,
            *mut [usize; 3],
            *mut SharedString,
        ) -> *mut c_void = std::mem::transmute(found.option);
        for (at, (value, label)) in options.iter().enumerate() {
            let place = list.byte_add(at * found.option_size);
            // A `String`, which it copies and then frees. One that owns no room is left
            // alone, where a `SharedString`'s tag would pass for room to free.
            let value = keep(value.as_ref());
            let mut value = [0, value.as_ptr().expose_provenance(), value.len()];
            let mut label = SharedString::new(keep(label.as_ref()));
            option(place.cast(), &mut value, &mut label);
        }
        let new: unsafe extern "C" fn(*mut Scratch, *const u8, usize) -> *mut Scratch =
            std::mem::transmute(found.new);
        new(&mut first, id.as_ptr(), id.len());
        let mut options = [options.len(), list.expose_provenance(), options.len()];
        std::mem::transmute::<usize, Step<[usize; 3]>>(found.options)(
            &mut second,
            &mut first,
            &mut options,
        );
        let mut value = SharedString::new(keep(chosen));
        if chosen.is_empty() {
            value.tag = NO_TEXT;
        }
        std::mem::transmute::<usize, Step<SharedString>>(found.chosen)(
            &mut first,
            &mut second,
            &mut value,
        );
        first.put(found.handler, handler.boxed());
        let into_any: unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement =
            std::mem::transmute(found.into_any);
        into_any(&mut element, &mut first);
    }
    Some(element)
}

#[repr(C, align(16))]
struct Scratch([u8; layout::SCRATCH]);

impl Scratch {
    const fn new() -> Self {
        Self([0; layout::SCRATCH])
    }

    /// Writes `value` over a default that owns nothing.
    fn put<T>(&mut self, at: usize, value: T) {
        assert!(at + size_of::<T>() <= self.0.len());
        // SAFETY: within the buffer.
        unsafe {
            self.0
                .as_mut_ptr()
                .add(at)
                .cast::<T>()
                .write_unaligned(value)
        };
    }
}

/// `call(self, value, window, app)` of a dropdown, whose place is at `self`.
unsafe extern "C" fn picked(
    at: *const c_void,
    value: *mut c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: the value the handler was made with, and a live text.
        let (at, value) = unsafe {
            let value = &*value.cast::<SharedString>();
            (at.cast::<usize>().read(), value.read())
        };
        let take = PICKS.with_borrow(|picks| picks.get(at).map(|(_, take, _)| take.clone()));
        if let Some(take) = take {
            take(&value, &unsafe { App::new(app) });
        }
    });
    unsafe { redraw(app) };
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
    unsafe { messages::redraw(PAGE.get(), app) };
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

/// Opens the page of the plugin `name` in place of the list.
pub fn open(name: &str) {
    TYPED.with_borrow_mut(HashMap::clear);
    OPENED.set(PLUGINS.iter().find(|plugin| plugin.name == name));
}

/// The page that is open, if one is.
///
/// # Safety
/// `window` and `app` are the live ones of the current render.
pub(super) unsafe fn opened(
    symbols: &Symbols,
    style: &Style,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Div> {
    let plugin = OPENED.get()?;
    let draw = plugin.page?;
    let mut page = Page {
        symbols,
        style,
        root: Some(styled(style, column(symbols), |pen| pen.gap(0.75))),
        name: plugin.name,
        changing: false,
        window,
        app,
    };
    page.buttons(vec![Choice::new("back", "Back to plugins", false, |_| {
        OPENED.set(None);
    })]);
    page.heading(plugin.name);
    page.line(plugin.description);
    draw(&mut page);
    // SAFETY: the live window and app of this render.
    unsafe { LEAVE.join(window, app) };
    if page.changing {
        unsafe { messages::next_frame(window, app) };
    }
    page.root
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

    /// An element under a title and what it is about, if there is anything to say.
    fn titled(&mut self, title: &str, about: &str, mut control: AnyElement) {
        let mut group = styled(self.style, column(self.symbols), |pen| {
            pen.gap(0.5);
            pen.shrinkable();
        });
        group = push(self.symbols, group, words(self.symbols, true, keep(title)));
        if !about.is_empty() {
            group = push(self.symbols, group, words(self.symbols, false, keep(about)));
        }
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
        texts = push(self.symbols, texts, words(self.symbols, true, keep(title)));
        if !about.is_empty() {
            texts = push(self.symbols, texts, words(self.symbols, false, keep(about)));
        }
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
