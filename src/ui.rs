//! Builds our settings page out of Discord's own elements.
use crate::{
    api::{
        App,
        messages::{self, Place},
        modal,
    },
    engine::find::ui::{self as layout, Ui as Symbols},
    plugins::{PLUGINS, Plugin, hide_media},
    style::{ALIGN_CENTER, ALIGN_FLEX_START, JUSTIFY_CENTER, Pen, Style},
};
use std::{
    cell::{Cell, UnsafeCell},
    ffi::c_void,
    sync::OnceLock,
};

#[repr(C)]
pub struct SharedString {
    tag: u8,
    padding: [u8; 7],
    text: *const u8,
    len: usize,
}

impl SharedString {
    pub const fn new(text: &'static str) -> Self {
        Self {
            tag: 0x18,
            padding: [0; 7],
            text: text.as_ptr(),
            len: text.len(),
        }
    }
}

#[repr(C, align(16))]
pub struct Div([u8; layout::DIV]);

/// Room for a Mana component before it goes into an element.
#[repr(C, align(16))]
pub struct Button([u8; layout::SCRATCH]);

/// Mana's `SwitchIndicator`, whose id is a named `ElementId`.
#[repr(C)]
struct Switch {
    id_kind: u64,
    id: SharedString,
    unused: u64,
    /// `Option<bool>`, `2` where the switch tells for itself.
    hovered: u8,
    checked: bool,
    disabled: bool,
    animated: bool,
    padding: [u8; 4],
}

/// An `Rc<dyn Fn(..)>` that lives on: its count never gets to zero.
#[repr(C)]
pub struct Handler {
    counts: UnsafeCell<[usize; 3]>,
    vtable: HandlerVtable,
}

#[repr(C)]
struct HandlerVtable {
    drop: usize,
    size: usize,
    align: usize,
    call: [HandlerFn; 3],
}

/// `call(self, ..)` with up to three arguments, which it may leave unread.
type HandlerFn = unsafe extern "C" fn(*const c_void, *mut c_void, *mut c_void, *mut c_void);

// SAFETY: only Discord's UI thread touches the counts.
unsafe impl Sync for Handler {}

impl Handler {
    pub const fn new(call: [HandlerFn; 3]) -> Self {
        Self::with_value(call, 0)
    }

    /// `value` is what the handler finds at its `self`.
    pub const fn with_value(call: [HandlerFn; 3], value: usize) -> Self {
        Self {
            counts: UnsafeCell::new([1 << 40, 1 << 40, value]),
            vtable: HandlerVtable {
                drop: 0,
                size: 8,
                align: 8,
                call,
            },
        }
    }

    /// The `Rc`'s two words.
    pub fn boxed(&'static self) -> [usize; 2] {
        [self.counts.get().addr(), (&raw const self.vtable).addr()]
    }
}

type NewFn = unsafe extern "C" fn(*mut Div, *const c_void) -> *mut Div;
type ChainFn = unsafe extern "C" fn(*mut Div, *mut Div) -> *mut Div;
type ChildFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut Div) -> *mut Div;
type TextFn = unsafe extern "C" fn(*mut Div, *const SharedString, *const SharedString) -> *mut Div;
type AnyFn = unsafe extern "C" fn(*mut c_void, *mut Div) -> *mut c_void;
static SYMBOLS: OnceLock<Symbols> = OnceLock::new();

pub fn initialize(symbols: Symbols) -> Result<(), String> {
    SYMBOLS
        .set(symbols)
        .map_err(|_| "UI already initialized".into())
}

fn chain(address: usize, mut div: Div) -> Div {
    let mut out = Div([0; layout::DIV]);
    unsafe { std::mem::transmute::<usize, ChainFn>(address)(&mut out, &mut div) };
    out
}

fn text(symbols: &Symbols, title: &'static str, description: &'static str) -> Div {
    let mut out = Div([0; layout::DIV]);
    unsafe {
        std::mem::transmute::<usize, TextFn>(symbols.text_block)(
            &mut out,
            &SharedString::new(title),
            &SharedString::new(description),
        );
    }
    out
}

fn push(symbols: &Symbols, mut parent: Div, mut child: Div) -> Div {
    let mut out = Div([0; layout::DIV]);
    unsafe {
        std::mem::transmute::<usize, ChildFn>(symbols.div_child_div)(
            &mut out,
            &mut parent,
            &mut child,
        )
    };
    out
}

fn element(symbols: &Symbols) -> Div {
    let mut div = Div([0; layout::DIV]);
    unsafe {
        std::mem::transmute::<usize, NewFn>(symbols.div_new)(
            &mut div,
            symbols.caller as *const c_void,
        )
    };
    chain(symbols.div_flex, div)
}

fn column(symbols: &Symbols) -> Div {
    chain(symbols.div_flex_col, element(symbols))
}

fn styled(style: &Style, mut div: Div, write: impl FnOnce(&Pen)) -> Div {
    // SAFETY: `div` is a live native Div owned by this frame.
    if let Some(pen) = unsafe { style.pen(div.0.as_mut_ptr()) } {
        write(&pen);
    }
    div
}

/// A press listener's vtable. It is zero-sized, so GPUI neither reads nor frees
/// the data pointer, which carries a number instead.
#[repr(C)]
pub struct PressVtable {
    drop: usize,
    size: usize,
    align: usize,
    call: [PressFn; 3],
}

impl PressVtable {
    pub const fn new(call: PressFn) -> Self {
        Self {
            drop: 0,
            size: 0,
            align: 1,
            call: [call; 3],
        }
    }
}

/// `call(self, &MouseDownEvent, phase, &Hitbox, &mut Window, &mut App)`.
pub type PressFn =
    unsafe extern "C" fn(usize, *const u8, u8, *const c_void, *mut c_void, *mut c_void);

static EDIT: Handler = Handler::new([edit_keywords; 3]);
static SWITCH_PRESS: PressVtable = PressVtable::new(switch_press);
thread_local! {
    /// The view the plugins page was last drawn in.
    static PAGE: Cell<Option<(u32, u32)>> = const { Cell::new(None) };
}
/// Where a style keeps its text's color, and whether it leans.
pub fn text_offsets() -> Option<(usize, usize)> {
    Some(SYMBOLS.get()?.style.as_ref()?.text_offsets())
}

/// Where a style keeps whether, and how, its element is laid out.
pub fn display_offset() -> Option<usize> {
    Some(SYMBOLS.get()?.style.as_ref()?.display)
}

/// The builders of Discord's elements, once they are found.
pub fn elements() -> Option<&'static Symbols> {
    SYMBOLS.get()
}

/// Discord's button, running `handler` when clicked.
pub fn button(id: &'static str, label: &'static str, handler: &'static Handler) -> Option<Button> {
    let controls = SYMBOLS.get()?.controls.as_ref()?;
    let mut button = Button([0; layout::SCRATCH]);
    // SAFETY: the builder fills a buffer larger than its button, whose handler
    // starts empty at the located offset.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const u8, usize, *const SharedString) -> *mut Button,
        >(controls.button_new)(
            &mut button,
            id.as_ptr(),
            id.len(),
            &SharedString::new(label),
        );
        button
            .0
            .as_mut_ptr()
            .add(controls.on_click)
            .cast::<[usize; 2]>()
            .write_unaligned(handler.boxed());
    }
    Some(button)
}

/// A column as wide as what it goes in.
pub fn full_column() -> Option<Div> {
    let symbols = SYMBOLS.get()?;
    Some(styled(symbols.style.as_ref()?, column(symbols), |pen| {
        pen.full_width();
    }))
}

pub fn push_child(parent: &mut Div, child: &mut AnyElement) {
    if let Some(symbols) = SYMBOLS.get() {
        // SAFETY: moves a live element into a live `Div`.
        unsafe { push_any(symbols, parent, child) };
    }
}

/// `dialog` centered over the settings, it and its surroundings listening for
/// presses.
pub fn backdrop(
    dialog: &mut AnyElement,
    card: &'static PressVtable,
    scrim: &'static PressVtable,
) -> Option<Div> {
    let symbols = SYMBOLS.get()?;
    let style = symbols.style.as_ref()?;
    let mut front = listen(symbols, element(symbols), 1, card);
    push_child(&mut front, dialog);
    let back = styled(style, element(symbols), |pen| {
        pen.cover();
        pen.align_items(ALIGN_CENTER);
        pen.justify_content(JUSTIFY_CENTER);
    });
    let back = match &symbols.paint {
        Some(paint) => painted(paint.background, back, paint.scrim),
        None => back,
    };
    let back = listen(symbols, back, 1, scrim);
    Some(push(symbols, back, front))
}

/// Lays `over` on the element in `slot`.
///
/// # Safety
/// `slot` holds a live rendered element, on the render thread.
pub unsafe fn cover(slot: *mut AnyElement, over: Div) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    let mut root = styled(style, element(symbols), |pen| pen.cover());
    unsafe {
        let mut below = slot.read();
        push_any(symbols, &mut root, &raw mut below);
        root = push(symbols, root, over);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut root);
    }
}

/// Calls `vtable` with the non-zero `data` when `div` is pressed.
fn listen(symbols: &Symbols, mut div: Div, data: usize, vtable: &'static PressVtable) -> Div {
    let (Some(style), Some(listen)) = (&symbols.style, &symbols.listen) else {
        return div;
    };
    // SAFETY: `div` is live and owns its interactivity, whose listeners are a
    // `Vec` of two-word boxes laid out `[capacity, pointer, length]`.
    unsafe {
        let Some(interactivity) = style.interactivity(div.0.as_mut_ptr()) else {
            return div;
        };
        let listeners = interactivity.add(listen.listeners).cast::<usize>();
        let vtable = (&raw const *vtable).addr();
        let length = listeners.add(2).read();
        if length == listeners.read() {
            std::mem::transmute::<usize, unsafe extern "C" fn(*mut usize)>(listen.grow)(listeners);
        }
        let slots = listeners.add(1).cast::<*mut [usize; 2]>().read();
        slots.add(length).write([data, vtable]);
        listeners.add(2).write(length + 1);
    }
    div
}

/// Whether the event reached its bubble phase over the pressed element.
pub unsafe fn pressed(phase: u8, hitbox: *const c_void, window: *const c_void) -> bool {
    phase == 0
        && SYMBOLS
            .get()
            .and_then(|symbols| symbols.listen.as_ref())
            .is_some_and(|listen| unsafe {
                std::mem::transmute::<
                    usize,
                    unsafe extern "C" fn(*const c_void, *const c_void) -> bool,
                >(listen.hovered)(hitbox, window)
            })
}

/// `call(self, event, window, app)` of the row's button.
unsafe extern "C" fn edit_keywords(
    _data: *const c_void,
    _event: *mut c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    hide_media::edit_keywords(&unsafe { App::new(app) });
}

unsafe extern "C" fn switch_press(
    _data: usize,
    _event: *const u8,
    phase: u8,
    hitbox: *const c_void,
    window: *mut c_void,
    app: *mut c_void,
) {
    if unsafe { pressed(phase, hitbox, window) } {
        hide_media::switch();
        unsafe {
            messages::redraw(PAGE.get(), app);
            App::new(app).redraw_messages();
        }
    }
}

/// Puts `line` at `place` of the message row in `row`: Mana's muted text, italic.
///
/// # Safety
/// `row` is a live rendered `AnyElement`, on Discord's render thread.
pub unsafe fn accessory(row: *mut c_void, line: &'static str, place: Place) {
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(style) = &symbols.style else {
        return;
    };
    let note = styled(style, element(symbols), |pen| {
        // Lines the note up with the message's text.
        pen.padding_left(4.5);
        match place {
            Place::Below => {}
            Place::Apart => pen.padding_top(0.5),
            Place::Within => pen.over_bottom(),
        }
        pen.italic();
    });
    /// A line of a message's text.
    const LINE: f32 = 1.375;
    let mut root = column(symbols);
    if place == Place::Within {
        root = styled(style, root, |pen| pen.least_height(LINE));
    }
    unsafe {
        let mut native = Button([0; layout::SCRATCH]);
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
        >(symbols.text_muted)(&mut native, &SharedString::new(line));
        let mut parent = note;
        let mut note = Div([0; layout::DIV]);
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(symbols.child_text)(&mut note, &mut parent, &mut native);
        // Moves the row into the column, which takes its place.
        let mut drawn = row.cast::<AnyElement>().read();
        push_any(symbols, &mut root, &raw mut drawn);
        root = push(symbols, root, note);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(row, &mut root);
    }
}

unsafe fn push_any(symbols: &Symbols, parent: &mut Div, child: *mut AnyElement) {
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void, *mut AnyElement)>(
            symbols.push,
        )(parent.0.as_mut_ptr().add(symbols.children).cast(), child);
    }
}

/// Discord's switch. It only shows a state, so what holds it takes the clicks.
fn switch(symbols: &Symbols, style: &Style, id: &'static str, on: bool, disabled: bool) -> Div {
    let mut holder = styled(style, element(symbols), |pen| pen.no_shrink());
    let Some(controls) = &symbols.controls else {
        return holder;
    };
    let mut switch = Switch {
        id_kind: 2,
        id: SharedString::new(id),
        unused: 0,
        hovered: 2,
        checked: on,
        disabled,
        animated: true,
        padding: [0; 4],
    };
    let mut element = AnyElement::empty();
    // SAFETY: moves the switch into an element; the location is any static one.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut AnyElement, *mut Switch, *const c_void) -> *mut AnyElement,
        >(controls.switch_into_any)(
            &mut element, &mut switch, symbols.caller as *const c_void
        );
        push_any(symbols, &mut holder, &raw mut element);
    }
    holder
}

/// A line of Discord's own text, wrapping where it has to: a heading, or muted.
fn words(symbols: &Symbols, heading: bool, line: &'static str) -> Div {
    // Text wraps in a column as wide as its parent, which a row does not limit.
    let mut parent = column(symbols);
    if let Some(style) = &symbols.style {
        parent = styled(style, parent, |pen| pen.shrinkable());
    }
    let mut out = Div([0; layout::DIV]);
    let mut native = Button([0; layout::SCRATCH]);
    let line = SharedString::new(line);
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        if heading {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(
                    *mut Button,
                    u32,
                    *const SharedString,
                    *const c_void,
                ) -> *mut Button,
            >(symbols.text_styled)(
                &mut native,
                symbols.title,
                &line,
                symbols.caller as *const c_void,
            );
        } else {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
            >(symbols.text_muted)(&mut native, &line);
        }
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(symbols.child_text)(&mut out, &mut parent, &mut native);
    }
    out
}

/// `div` painted with one of Discord's colors.
fn painted(painter: usize, mut div: Div, color: u32) -> Div {
    let mut out = Div([0; layout::DIV]);
    // SAFETY: Discord's own builder, which moves the box into a buffer that is
    // larger than it.
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut Div, *mut Div, u32) -> *mut Div>(
            painter,
        )(&mut out, &mut div, color);
    }
    out
}

/// A column that looks like Discord's own cards.
fn card(symbols: &Symbols, style: &Style) -> Div {
    let card = styled(style, column(symbols), |pen| {
        pen.gap(0.5);
        pen.padding(0.75);
        pen.rounded(0.5);
        if symbols.paint.is_some() {
            pen.outline(true);
        }
    });
    let Some(paint) = &symbols.paint else {
        return card;
    };
    let card = painted(paint.background, card, paint.surface);
    painted(paint.border, card, paint.outline)
}

/// A plugin's name and authors beside its switch, over its description.
fn plugin_card(symbols: &Symbols, style: &Style, plugin: &Plugin, authors: &'static str) -> Div {
    let hides_media = plugin.name == hide_media::PLUGIN.name;
    let toggles = hides_media && hide_media::ready();
    let on = plugin.required || toggles && hide_media::enabled();
    let mut control = switch(symbols, style, plugin.name, on, !toggles);
    if toggles {
        control = listen(symbols, control, 1, &SWITCH_PRESS);
    }
    let title = styled(style, column(symbols), |pen| pen.share());
    let title = push(symbols, title, text(symbols, plugin.name, authors));
    let mut header = styled(style, element(symbols), |pen| {
        pen.gap(0.5);
        pen.align_items(ALIGN_FLEX_START);
    });
    header = push(symbols, header, title);
    if toggles
        && modal::ready()
        && let Some(controls) = &symbols.controls
        && let Some(mut edit) = button("waveycord-keywords-edit", "Edit", &EDIT)
    {
        let mut holder = Div([0; layout::DIV]);
        let mut parent = styled(style, element(symbols), |pen| pen.no_shrink());
        // SAFETY: Discord's own builder, which moves both.
        unsafe {
            std::mem::transmute::<
                usize,
                unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
            >(controls.child)(&mut holder, &mut parent, &mut edit);
        }
        header = push(symbols, header, holder);
    }
    header = push(symbols, header, control);
    let card = styled(style, card(symbols, style), |pen| pen.share());
    let card = push(symbols, card, header);
    push(symbols, card, words(symbols, false, plugin.description))
}

/// Who made each plugin, in the order of [`PLUGINS`].
fn authors() -> &'static [&'static str] {
    static AUTHORS: OnceLock<Vec<&'static str>> = OnceLock::new();
    AUTHORS.get_or_init(|| {
        PLUGINS
            .iter()
            .map(|plugin| &*Box::leak(format!("by {}", plugin.author_names()).into_boxed_str()))
            .collect()
    })
}

/// The plugins that are `required` or not and found by `search`, two to a row.
fn grid(symbols: &Symbols, style: &Style, required: bool, search: &str) -> Div {
    let found = PLUGINS
        .iter()
        .zip(authors())
        .filter(|(plugin, _)| plugin.required == required && plugin.found_by(search))
        .collect::<Vec<_>>();
    if found.is_empty() {
        return words(symbols, false, "No plugins meet the search criteria.");
    }
    let mut grid = styled(style, column(symbols), |pen| pen.gap(1.0));
    for pair in found.chunks(2) {
        let mut row = styled(style, element(symbols), |pen| pen.gap(1.0));
        for (plugin, authors) in pair {
            row = push(symbols, row, plugin_card(symbols, style, plugin, authors));
        }
        if pair.len() == 1 {
            let spacer = styled(style, element(symbols), |pen| pen.share());
            row = push(symbols, row, spacer);
        }
        grid = push(symbols, grid, row);
    }
    grid
}

/// Vencord's page: how plugins work, a search, the plugins, then those that are
/// required.
fn catalog(
    symbols: &Symbols,
    style: &Style,
    mut root: Div,
    window: *mut c_void,
    app: *mut c_void,
) -> Div {
    let heading = |root, title| push(symbols, root, words(symbols, true, title));
    let about = text(
        symbols,
        "Plugin Management",
        "These are Vencord's plugins, rewritten for native Discord. Those with a dimmed \
         switch are still to come.",
    );
    root = push(symbols, root, push(symbols, card(symbols, style), about));
    let mut search = String::new();
    // SAFETY: the live window and app of this render.
    if let Some((mut field, typed)) = unsafe { modal::search(window, app) } {
        root = heading(root, "Search for a plugin");
        push_child(&mut root, &mut field);
        search = typed.trim().to_lowercase();
    }
    root = heading(root, "Plugins");
    root = push(symbols, root, grid(symbols, style, false, &search));
    if let Some(paint) = &symbols.paint {
        let line = styled(style, element(symbols), |pen| pen.outline(false));
        root = push(symbols, root, painted(paint.border, line, paint.outline));
    }
    root = heading(root, "Required Plugins");
    push(symbols, root, grid(symbols, style, true, &search))
}

/// Draws our page into `out`, with Discord's own page, `native`, below it.
///
/// # Safety
/// All are those of a live render, on its thread.
pub unsafe fn render(
    out: *mut c_void,
    native: *mut AnyElement,
    window: *mut c_void,
    app: *mut c_void,
) {
    PAGE.set(unsafe { messages::current_view(window.cast()) });
    let symbols = SYMBOLS.wait();
    let mut root = column(symbols);
    if let Some(style) = &symbols.style {
        root = styled(style, root, |pen| pen.gap(1.0));
        root = catalog(symbols, style, root, window, app);
    } else {
        for (plugin, authors) in PLUGINS.iter().zip(authors()) {
            root = push(symbols, root, text(symbols, plugin.name, authors));
        }
    }
    root = push(
        symbols,
        root,
        text(
            symbols,
            "Phoenix developer settings",
            "Discord's own page, which this one takes the place of.",
        ),
    );
    unsafe {
        push_any(symbols, &mut root, native);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(out, &mut root);
    }
}

#[repr(C, align(8))]
pub struct AnyElement(pub [u8; layout::ANY_ELEMENT]);

impl AnyElement {
    pub const fn empty() -> Self {
        Self([0; layout::ANY_ELEMENT])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_string_layout_matches_the_static_variant() {
        let value = SharedString::new("Waveycord");
        assert_eq!(std::mem::size_of::<SharedString>(), 24);
        assert_eq!(value.tag, 0x18);
        assert_eq!(value.len, 9);
        assert_eq!(value.text, "Waveycord".as_ptr());
    }
}
