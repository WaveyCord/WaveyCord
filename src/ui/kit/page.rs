//! Builder methods for a plugin's settings [`Page`].
use super::{Run, TYPED, action, handler, select};
use crate::{
    api::{App, modal},
    engine::find::ui::Ui as Symbols,
    style::{ALIGN_CENTER, Style},
    ui::{
        boxes::{AnyElement, Div, column, element, painted, push, push_child, styled},
        buttons::{Button, Look, button, dressed, holding, icon_button, shrink, switch},
        handlers::{ACTION_PRESS, listen},
        strings::keep,
        wording::{body, words},
    },
};
use std::{ffi::c_void, rc::Rc};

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
    pub(super) symbols: &'a Symbols,
    pub(super) style: &'a Style,
    pub(super) root: Option<Div>,
    pub(super) name: &'static str,
    pub(super) changing: bool,
    pub(super) window: *mut c_void,
    pub(super) app: *mut c_void,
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

    /// Text as in a message, but for its formatting.
    pub fn text(&mut self, text: &str) {
        self.add(body(self.symbols, keep(text)));
    }

    pub fn line(&mut self, text: &str) {
        self.add(words(self.symbols, false, keep(text)));
    }

    /// Has the page draw again and again, as something on it is about to change.
    pub fn changing(&mut self) {
        self.changing = true;
    }

    fn button(&self, choice: Choice) -> Option<Div> {
        holding(self.symbols, self.style, self.pressed(choice)?)
    }

    /// A small button, filled if it is the chosen one.
    pub fn small(&self, choice: Choice) -> Option<Div> {
        let mut button = self.pressed(choice)?;
        // SAFETY: ours, and in nothing yet.
        unsafe { shrink(&raw mut button) };
        holding(self.symbols, self.style, button)
    }

    fn pressed(&self, choice: Choice) -> Option<Button> {
        let id = keep(&format!("waveycord-{}-{}", self.name, choice.name));
        let button = button(id, keep(&choice.label), handler(action(id, choice.run)))?;
        let look = if choice.chosen {
            Look::Primary
        } else {
            Look::Secondary
        };
        Some(match self.symbols.controls.as_ref()?.looks.as_ref() {
            Some(looks) => dressed(looks, button, look),
            None => button,
        })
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
        // What was typed the last time the page was open may be a key.
        if let Some(field) = self.search(name, value, None, take) {
            self.titled(title, about, field);
        }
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

    /// Has nothing but `div` on the page.
    pub fn whole(&mut self, div: Div) {
        self.root = Some(div);
    }

    /// The window and the app that the page is drawn with.
    pub fn around(&self) -> (*mut c_void, *mut c_void) {
        (self.window, self.app)
    }

    /// A small button that is an icon, filled while it is `on`.
    pub fn tool(
        &self,
        name: &str,
        icon: &str,
        label: &str,
        on: bool,
        run: impl Fn(&App) + 'static,
    ) -> Option<Div> {
        let id = keep(&format!("waveycord-{}-{name}", self.name));
        let handler = handler(action(id, Rc::new(run)));
        let mut button = icon_button(id, icon, keep(label), handler)?;
        if on {
            let looks = self.symbols.controls.as_ref()?.looks.as_ref()?;
            button = dressed(looks, button, Look::Primary);
        }
        // SAFETY: ours, and in nothing yet.
        unsafe { shrink(&raw mut button) };
        holding(self.symbols, self.style, button)
    }

    /// Discord's text field without a title. What is typed goes to `take` as it changes. With
    /// a `label` for screen readers, it is a small one.
    pub fn search(
        &mut self,
        name: &str,
        value: &str,
        label: Option<&'static str>,
        take: impl FnOnce(&str),
    ) -> Option<AnyElement> {
        let id = format!("{}-{name}", self.name);
        // SAFETY: the live window and app of the render this page is for.
        let (field, typed) = unsafe {
            if !TYPED.with_borrow(|known| known.contains_key(&id)) {
                modal::refill(&id, value, self.app);
            }
            modal::kept_field(&id, value, label, self.window, self.app)?
        };
        let before = TYPED.with_borrow_mut(|known| known.insert(id, typed.clone()));
        if before.is_some_and(|before| before != typed) {
            take(typed.trim());
        }
        Some(field)
    }

    /// A thin line across.
    pub fn divider(&mut self) {
        if let Some(paint) = &self.symbols.paint {
            let line = styled(self.style, element(self.symbols), |pen| pen.outline(false));
            self.add(painted(paint.border, line, paint.outline));
        }
    }
}
