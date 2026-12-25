//! Builds our settings page out of Discord's own elements.
use crate::{
    api::{
        App, composer,
        decorations::Sign,
        messages::{self, Accessory, Place},
        modal, theme,
    },
    engine::find::{
        inline,
        select::Select,
        ui::{self as layout, Looks, Ui as Symbols},
    },
    plugins::{
        self, CREDIT, PLUGINS, Plugin,
        status::{self, Status},
    },
    style::{ALIGN_CENTER, JUSTIFY_CENTER, Pen, Style},
};
pub mod kit;

use std::{
    cell::{Cell, UnsafeCell},
    collections::BTreeSet,
    ffi::c_void,
    rc::Rc,
    sync::{Mutex, OnceLock, PoisonError},
};

#[repr(C)]
pub struct SharedString {
    tag: u8,
    padding: [u8; 7],
    text: *const u8,
    len: usize,
}

impl SharedString {
    /// What this says.
    ///
    /// # Safety
    /// It is a live one of Discord's.
    unsafe fn read(&self) -> String {
        /// The two counts ahead of what an `Arc` shares.
        const COUNTS: usize = 16;
        let start = match self.tag {
            0..=0x17 => (&raw const *self).cast::<u8>().wrapping_add(1),
            0x18 => self.text,
            _ => self.text.wrapping_add(COUNTS),
        };
        let length = match self.tag {
            0..=0x17 => self.tag.into(),
            _ => self.len,
        };
        // SAFETY: its tag is how long a short one is, or tells where a long one is.
        let bytes = unsafe { std::slice::from_raw_parts(start, length) };
        String::from_utf8_lossy(bytes).into_owned()
    }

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
/// `into_any(out, &mut component, &Location) -> out`.
type ComponentFn =
    unsafe extern "C" fn(*mut AnyElement, *mut Button, *const c_void) -> *mut AnyElement;
type AnyFn = unsafe extern "C" fn(*mut c_void, *mut Div) -> *mut c_void;
static SYMBOLS: OnceLock<Symbols> = OnceLock::new();
static SELECT: OnceLock<Select> = OnceLock::new();

/// Before the page is drawn.
pub fn set_select(found: Select) {
    let _ = SELECT.set(found);
}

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

static ACTION_PRESS: PressVtable = PressVtable::new(action_press);
thread_local! {
    /// The view the plugins page was last drawn in.
    static PAGE: Cell<Option<(u32, u32)>> = const { Cell::new(None) };
    static FILTER: Cell<Filter> = const { Cell::new(Filter::All) };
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

/// Which of Mana's looks a button has.
#[derive(Clone, Copy)]
#[repr(u8)]
enum Look {
    Primary = 0,
    Secondary = 1,
    /// Only its icon shows.
    Bare = 8,
}

/// Gives `button` a look, the middle one of Mana's three sizes, and an icon of 24 pixels.
fn dressed(looks: &Looks, mut button: Button, look: Look) -> Button {
    const MIDDLE: u8 = 1;
    const ICON: u32 = 3;
    let start = button.0.as_mut_ptr();
    // SAFETY: the located fields of a button that is ours.
    unsafe {
        start.add(looks.style).write(look as u8);
        start.add(looks.size).write(MIDDLE);
        start
            .add(looks.icon_size)
            .cast::<u32>()
            .write_unaligned(ICON);
    }
    button
}

/// `button` with no background or border, even while it is hovered or pressed: only
/// its icon changes color then.
fn plain(looks: &Looks, mut button: Button) -> Button {
    let start = button.0.as_mut_ptr();
    for at in [looks.background, looks.background + layout::COLORS] {
        // SAFETY: the located fields of a button that is ours.
        unsafe {
            start
                .add(at)
                .cast::<[u32; 4]>()
                .write_unaligned([1, 0, 0, 0])
        };
    }
    button
}

/// Discord's button for the Mana icon `name`, which only shows more on hover.
fn icon_button(
    id: &'static str,
    name: &str,
    label: &'static str,
    handler: &'static Handler,
) -> Option<Button> {
    let controls = SYMBOLS.get()?.controls.as_ref()?;
    let looks = controls.looks.as_ref()?;
    let icon = crate::api::icon(name)?;
    let mut button = Button([0; layout::SCRATCH]);
    // SAFETY: as for `button`, which this one starts out as.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(
                *mut Button,
                *const u8,
                usize,
                u32,
                *const SharedString,
            ) -> *mut Button,
        >(looks.icon_new)(
            &mut button,
            id.as_ptr(),
            id.len(),
            u32::from(icon),
            &SharedString::new(label),
        );
        button
            .0
            .as_mut_ptr()
            .add(controls.on_click)
            .cast::<[usize; 2]>()
            .write_unaligned(handler.boxed());
    }
    Some(dressed(looks, button, Look::Bare))
}

/// The Mana icon `name`, `size` pixels large and in `color`, as `0xRRGGBBAA`.
fn icon(symbols: &Symbols, name: &str, size: f32, color: u32) -> Option<AnyElement> {
    use inline::icon as at;
    let make = symbols.inline.as_ref()?.icon_into_any;
    let name = crate::api::icon(name)?;
    let mut icon = Button([0; layout::SCRATCH]);
    let mut out = AnyElement::empty();
    // SAFETY: fills in all that Discord does, in a buffer larger than an icon, which
    // the builder then moves.
    unsafe {
        let start = icon.0.as_mut_ptr();
        start.add(at::ID).cast::<u64>().write_unaligned(u64::MAX);
        start
            .add(at::COLORS)
            .cast::<[u32; 2]>()
            .write_unaligned([1, color]);
        start
            .add(at::SIZE)
            .cast::<u32>()
            .write_unaligned(at::CUSTOM);
        start.add(at::SIZE + 4).cast::<f32>().write_unaligned(size);
        start.add(at::EXTRA).write(0xff);
        start
            .add(at::SCALE)
            .cast::<[f32; 2]>()
            .write_unaligned([1.0_f32, 0.0]);
        start.add(at::NAME).cast::<u16>().write_unaligned(name);
        start.add(at::MIRRORS).write(0);
        std::mem::transmute::<usize, ComponentFn>(make)(
            &mut out,
            &mut icon,
            symbols.caller as *const c_void,
        );
    }
    Some(out)
}

/// Mana's button that is only its label, in the style of muted text around it.
fn text_button(
    symbols: &Symbols,
    id: &'static str,
    label: &'static str,
    handler: &'static Handler,
) -> Option<AnyElement> {
    let inline = symbols.inline.as_ref()?;
    let mut button = Button([0; layout::SCRATCH]);
    let mut out = AnyElement::empty();
    // SAFETY: as for `button`: its handler starts empty at the located offset, and the
    // style is one that Discord's text has.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const u8, usize, *const SharedString) -> *mut Button,
        >(inline.link_new)(
            &mut button,
            id.as_ptr(),
            id.len(),
            &SharedString::new(label),
        );
        let start = button.0.as_mut_ptr();
        start
            .add(inline.link_click)
            .cast::<[usize; 2]>()
            .write_unaligned(handler.boxed());
        start
            .add(inline.link_text)
            .cast::<u16>()
            .write_unaligned(inline.muted);
        std::mem::transmute::<usize, ComponentFn>(inline.link_into_any)(
            &mut out,
            &mut button,
            symbols.caller as *const c_void,
        );
    }
    Some(out)
}

/// Puts `signs` after the element in `slot`.
///
/// # Safety
/// `slot` holds a live element that was just made.
pub unsafe fn signs_after(slot: *mut AnyElement, signs: &[Sign]) {
    let Some((symbols, style)) = SYMBOLS
        .get()
        .and_then(|symbols| Some((symbols, symbols.style.as_ref()?)))
    else {
        return;
    };
    let mut group = styled(style, element(symbols), |pen| {
        pen.gap(0.125);
        pen.align_items(ALIGN_CENTER);
        pen.no_shrink();
    });
    let made = signs.iter().filter_map(|sign| unsafe {
        icon(symbols, sign.icon, sign.size, theme::color(sign.color)?)
    });
    for mut made in made.collect::<Vec<_>>() {
        unsafe { push_any(symbols, &mut group, &raw mut made) };
    }
    let mut row = styled(style, element(symbols), |pen| {
        pen.gap(0.25);
        pen.align_items(ALIGN_CENTER);
    });
    unsafe {
        let mut theirs = slot.read();
        push_any(symbols, &mut row, &raw mut theirs);
        row = push(symbols, row, group);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut row);
    }
}

/// A box that is as large as the `button` in it.
fn holding(symbols: &Symbols, style: &Style, mut button: Button) -> Option<Div> {
    let controls = symbols.controls.as_ref()?;
    let mut holder = Div([0; layout::DIV]);
    let mut parent = styled(style, element(symbols), |pen| pen.no_shrink());
    // SAFETY: Discord's own builder, which moves both.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(controls.child)(&mut holder, &mut parent, &mut button);
    }
    Some(holder)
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

/// A press on what stands for the action before `data`.
unsafe extern "C" fn action_press(
    data: usize,
    _event: *const u8,
    phase: u8,
    hitbox: *const c_void,
    window: *mut c_void,
    app: *mut c_void,
) {
    if unsafe { pressed(phase, hitbox, window) } {
        unsafe { kit::run(data - 1, app) };
    }
}

/// Draws our page again.
///
/// # Safety
/// `app` is the live app GPUI hands a listener.
pub unsafe fn redraw(app: *mut c_void) {
    unsafe { messages::redraw(PAGE.get(), app) };
}

/// Puts `buttons` before the element in `slot`, in a row. `clicked` is given what
/// each does.
///
/// # Safety
/// `slot` holds a live rendered element, on the render thread.
pub unsafe fn beside(
    slot: *mut AnyElement,
    buttons: &[(composer::Button, composer::Look)],
    clicked: fn(fn(&App), &App),
) {
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(style) = &symbols.style else {
        return;
    };
    let mut row = styled(style, element(symbols), |pen| pen.align_items(ALIGN_CENTER));
    for (button, look) in buttons {
        let click = button.click;
        let at = kit::action(button.id, Rc::new(move |app: &App| clicked(click, app)));
        let Some(made) = icon_button(button.id, look.icon, look.label, kit::handler(at)) else {
            continue;
        };
        let looks = symbols
            .controls
            .as_ref()
            .and_then(|controls| controls.looks.as_ref());
        let made = match looks {
            Some(looks) if look.on => dressed(looks, made, Look::Primary),
            _ => made,
        };
        if let Some(status) = look.status {
            row = push(symbols, row, muted(symbols, status));
        }
        if let Some(made) = holding(symbols, style, made) {
            row = push(symbols, row, made);
        }
    }
    unsafe {
        let mut theirs = slot.read();
        push_any(symbols, &mut row, &raw mut theirs);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(slot.cast(), &mut row);
    }
}

/// A short line of Discord's muted text, as wide as it is.
fn muted(symbols: &Symbols, line: &'static str) -> Div {
    let mut parent = element(symbols);
    let mut out = Div([0; layout::DIV]);
    let mut native = Button([0; layout::SCRATCH]);
    // SAFETY: Discord's own builders, into buffers larger than their types.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
        >(symbols.text_muted)(&mut native, &SharedString::new(line));
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div,
        >(symbols.child_text)(&mut out, &mut parent, &mut native);
    }
    out
}

/// `text`, kept for good: elements read their text at any time. Every text is kept
/// once.
pub fn keep(text: &str) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(known) = kept.get(text) {
        return known;
    }
    let new = &*Box::leak(text.to_owned().into_boxed_str());
    kept.insert(new);
    new
}

/// Puts `note` at its place of the message row in `row`: Mana's muted text, italic
/// where it is all that is left of the message.
///
/// # Safety
/// `row` is a live rendered `AnyElement`, on Discord's render thread.
pub unsafe fn accessory(row: *mut c_void, message: u64, note: &Accessory) {
    /// A line of a message's text.
    const LINE: f32 = 1.375;
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(style) = &symbols.style else {
        return;
    };
    let mut lines = styled(style, column(symbols), |pen| {
        // Lines the note up with the message's text, which ends before the edge.
        pen.padding_left(4.5);
        pen.padding_right(3.0);
        match note.place {
            Place::Below => {}
            Place::Apart => pen.padding_top(0.5),
            Place::Within => pen.over_bottom(),
        }
        if note.italic {
            pen.italic();
        }
    });
    // SAFETY: the message above was just drawn.
    let sign = note.icon.and_then(|name| unsafe {
        let color = theme::color("text-muted")?;
        icon(symbols, name, 16.0, color)
    });
    lines = match sign {
        Some(mut sign) => {
            let mut line = styled(style, element(symbols), |pen| pen.gap(0.25));
            // As tall as a line, to be in the middle of the first one.
            let mut holder = styled(style, element(symbols), |pen| {
                pen.no_shrink();
                pen.align_items(ALIGN_CENTER);
                pen.tall(LINE);
            });
            unsafe { push_any(symbols, &mut holder, &raw mut sign) };
            line = push(symbols, line, holder);
            line = push(symbols, line, words(symbols, false, note.text));
            push(symbols, lines, line)
        }
        None => push(symbols, lines, words(symbols, false, note.text)),
    };
    if let Some(link) = &note.link {
        let press = link.press;
        let run = Rc::new(move |app: &App| press(message, app));
        let id = keep(&format!("waveycord-{}-{message}", link.label));
        let handler = kit::handler(kit::action(id, run));
        if let Some(mut pressed) = text_button(symbols, id, link.label, handler) {
            let mut line = styled(style, element(symbols), |pen| pen.align_items(ALIGN_CENTER));
            line = push(symbols, line, muted(symbols, link.around[0]));
            unsafe { push_any(symbols, &mut line, &raw mut pressed) };
            line = push(symbols, line, muted(symbols, link.around[1]));
            lines = push(symbols, lines, line);
        }
    }
    let mut root = column(symbols);
    if note.place == Place::Within {
        root = styled(style, root, |pen| pen.least_height(LINE));
    }
    unsafe {
        // Moves the row into the column, which takes its place.
        let mut drawn = row.cast::<AnyElement>().read();
        push_any(symbols, &mut root, &raw mut drawn);
        root = push(symbols, root, lines);
        std::mem::transmute::<usize, AnyFn>(symbols.div_into_any)(row, &mut root);
    }
}

/// Lays `color`, as `0xRRGGBBAA`, behind the message row in `row`.
///
/// # Safety
/// As for [`accessory`].
pub unsafe fn behind(row: *mut c_void, color: u32) {
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(paint) = &symbols.paint else {
        return;
    };
    let mut root = painted(paint.background, column(symbols), color);
    unsafe {
        // Moves the row into the column, which takes its place.
        let mut drawn = row.cast::<AnyElement>().read();
        push_any(symbols, &mut root, &raw mut drawn);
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

/// How the page turns `plugin` on and off, once it can.
fn controls(plugin: &Plugin) -> Option<&'static plugins::Controls> {
    plugin.controls.filter(|controls| (controls.ready)())
}

fn enabled(plugin: &Plugin) -> bool {
    plugin.required || controls(plugin).is_some_and(|controls| (controls.enabled)())
}

/// Which plugins the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Filter {
    All,
    Enabled,
    Disabled,
    /// Those that are more than a definition.
    Available,
}

impl Filter {
    const ALL: [Self; 4] = [Self::All, Self::Enabled, Self::Disabled, Self::Available];

    fn label(self) -> &'static str {
        match self {
            Self::All => "Show All",
            Self::Enabled => "Show Enabled",
            Self::Disabled => "Show Disabled",
            Self::Available => "Show Available",
        }
    }

    fn shows(self, plugin: &Plugin, enabled: bool) -> bool {
        match self {
            Self::All => true,
            Self::Enabled => enabled,
            Self::Disabled => !enabled,
            Self::Available => plugin.start.is_some(),
        }
    }
}

/// A dropdown of the filters.
fn filters(symbols: &Symbols, style: &Style) -> Option<Div> {
    let options = Filter::ALL.map(|filter| (filter.label(), filter.label()));
    let choose = |label: &str, _: &App| {
        if let Some(filter) = Filter::ALL.into_iter().find(|known| known.label() == label) {
            FILTER.set(filter);
        }
    };
    let chosen = FILTER.get().label();
    let mut select = kit::select("waveycord-filter", &options, chosen, Rc::new(choose))?;
    let mut holder = styled(style, column(symbols), |pen| pen.share());
    // SAFETY: a live element, moved into a live box.
    unsafe { push_any(symbols, &mut holder, &raw mut select) };
    Some(holder)
}

/// A plugin's name and who made it beside its switch, over its description.
fn plugin_card(symbols: &Symbols, style: &Style, plugin: &Plugin) -> Div {
    let controls = controls(plugin);
    let on = enabled(plugin);
    let mut control = switch(symbols, style, plugin.name, on, controls.is_none());
    if let Some(controls) = controls {
        let flip = Rc::new(move |app: &App| {
            (controls.switch)();
            app.redraw_messages();
        });
        let at = kit::action(&format!("switch-{}", plugin.name), flip);
        control = listen(symbols, control, at + 1, &ACTION_PRESS);
    }
    let title = styled(style, column(symbols), |pen| pen.share());
    let title = push(symbols, title, text(symbols, plugin.name, CREDIT));
    // The gear's button is larger than its icon, which leaves 16 pixels between that
    // and the switch.
    let mut header = styled(style, element(symbols), |pen| {
        pen.gap(0.75);
        pen.align_items(ALIGN_CENTER);
    });
    header = push(symbols, header, title);
    if let Some(open) = controls.and_then(|controls| controls.settings)
        && modal::ready()
    {
        let id = keep(&format!("waveycord-settings-{}", plugin.name));
        let handler = kit::handler(kit::action(id, Rc::new(open)));
        let gear = icon_button(id, "Settings", "Settings", handler)
            .and_then(|gear| {
                let looks = symbols.controls.as_ref()?.looks.as_ref()?;
                Some(plain(looks, gear))
            })
            .or_else(|| button(id, "Settings", handler));
        if let Some(gear) = gear.and_then(|gear| holding(symbols, style, gear)) {
            header = push(symbols, header, gear);
        }
    }
    header = push(symbols, header, control);
    let card = styled(style, card(symbols, style), |pen| pen.share());
    let card = push(symbols, card, header);
    push(symbols, card, words(symbols, false, plugin.description))
}

/// The plugins that are `required` or not and found by `search`, two to a row.
fn grid(symbols: &Symbols, style: &Style, required: bool, search: &str) -> Div {
    let found = PLUGINS
        .iter()
        .filter(|plugin| {
            plugin.required == required
                && FILTER.get().shows(plugin, enabled(plugin))
                && plugin.found_by(search)
        })
        .collect::<Vec<_>>();
    if found.is_empty() {
        return words(symbols, false, "No plugins meet the search criteria.");
    }
    let mut grid = styled(style, column(symbols), |pen| pen.gap(1.0));
    for pair in found.chunks(2) {
        let mut row = styled(style, element(symbols), |pen| pen.gap(1.0));
        for plugin in pair {
            row = push(symbols, row, plugin_card(symbols, style, plugin));
        }
        if pair.len() == 1 {
            let spacer = styled(style, element(symbols), |pen| pen.share());
            row = push(symbols, row, spacer);
        }
        grid = push(symbols, grid, row);
    }
    grid
}

/// How many plugins there are, and which of them are how far.
fn progress(symbols: &Symbols, style: &Style) -> Div {
    let written = |plugin: &&Plugin| plugin.start.is_some();
    let count = PLUGINS.iter().filter(written).count();
    let title = keep(&format!("{count} of {} plugins ported", PLUGINS.len()));
    let mut card = push(
        symbols,
        card(symbols, style),
        text(
            symbols,
            title,
            "Working means that someone tried it in Discord.",
        ),
    );
    for status in Status::ALL {
        let of = |plugin: &&Plugin| status::of(plugin.name) == Some(status);
        let names = PLUGINS.iter().filter(written).filter(of);
        let names = names.map(|plugin| plugin.name).collect::<Vec<_>>();
        if !names.is_empty() {
            let title = keep(&format!("{}: {}", status.label(), names.len()));
            card = push(symbols, card, text(symbols, title, keep(&names.join(", "))));
        }
    }
    card
}

/// The page: how plugins work, how far they are, a search, the plugins, then those that are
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
    root = heading(root, "Progress");
    root = push(symbols, root, progress(symbols, style));
    root = heading(root, "Filters");
    let mut search = String::new();
    let mut row = styled(style, element(symbols), |pen| {
        pen.gap(1.0);
        pen.align_items(ALIGN_CENTER);
    });
    // SAFETY: the live window and app of this render.
    if let Some((mut field, typed)) = unsafe { modal::kept_field("search", "", window, app) } {
        let mut holder = styled(style, column(symbols), |pen| pen.share());
        push_child(&mut holder, &mut field);
        row = push(symbols, row, holder);
        search = typed.trim().to_lowercase();
    }
    if let Some(filters) = filters(symbols, style) {
        row = push(symbols, row, filters);
    }
    root = push(symbols, root, row);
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
        // SAFETY: the live window and app of this render.
        root = match unsafe { kit::opened(symbols, style, window, app) } {
            Some(page) => push(symbols, root, page),
            None => catalog(symbols, style, root, window, app),
        };
    } else {
        for plugin in PLUGINS.iter() {
            root = push(symbols, root, text(symbols, plugin.name, CREDIT));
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
    fn filters_show_what_they_say() {
        let count = |filter: Filter, on: fn(&Plugin) -> bool| {
            let shown = PLUGINS
                .iter()
                .filter(|plugin| filter.shows(plugin, on(plugin)));
            shown.count()
        };
        let on = |plugin: &Plugin| plugin.required;
        assert_eq!(count(Filter::All, on), PLUGINS.len());
        assert_eq!(count(Filter::Enabled, on), 1);
        assert_eq!(count(Filter::Disabled, on), PLUGINS.len() - 1);
        assert_eq!(count(Filter::Available, on), 9);
    }

    #[test]
    fn native_string_layout_matches_the_static_variant() {
        let value = SharedString::new("Waveycord");
        assert_eq!(std::mem::size_of::<SharedString>(), 24);
        assert_eq!(value.tag, 0x18);
        assert_eq!(value.len, 9);
        assert_eq!(value.text, "Waveycord".as_ptr());
    }
}
