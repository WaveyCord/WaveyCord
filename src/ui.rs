// Native ABI/locator bindings adapted from Sunbird (EUPL-1.2); see THIRD_PARTY.md.
use crate::{
    api::{App, messages, modal},
    plugins::{PLUGINS, Plugin, hide_media},
    style::{self, ALIGN_CENTER, ALIGN_FLEX_START, JUSTIFY_CENTER, Pen, Style},
};
use phoenix_sigs::{
    index::{Func, Index, Op, Reg, Value, flow},
    layout,
    locate::{
        abi::{
            Abi,
            Arg::{Ptr, Scalar},
        },
        gpui_layout::DivLayout,
        modal::{ListenerPush, dismiss},
    },
};
use std::{
    cell::{Cell, UnsafeCell},
    collections::HashMap,
    ffi::c_void,
    sync::{Mutex, OnceLock, PoisonError},
};

pub struct Symbols {
    caller_loc: usize,
    div_new: usize,
    div_flex: usize,
    div_flex_col: usize,
    div_child_div: usize,
    div_into_any: usize,
    text_block: usize,
    div_push_any: usize,
    /// `muted(out, &string) -> out`, Mana's text as a row's description has it.
    text_muted: usize,
    /// `Div::child::<Text>(out, &mut parent, &mut text) -> out`.
    child_text: usize,
    children_offset: usize,
    style: Option<Style>,
    listen: Option<Listen>,
    controls: Option<Controls>,
}

/// Discord's button, the settings row that holds one, and its switch.
struct Controls {
    /// `Button::new(out, id, length, &label) -> out`.
    button_new: usize,
    /// The button's `Option<Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>>`.
    on_click: usize,
    /// `ActionRow(out, &title, &subtitle, &mut button) -> out`.
    action_row: usize,
    /// `SwitchIndicator::into_any(out, &mut switch, &Location) -> out`.
    switch_into_any: usize,
}

/// How to listen for presses on a `Div`, whose style must be located too.
struct Listen {
    /// `Interactivity`'s `Vec<Box<dyn Fn(..)>>` of mouse-down listeners.
    listeners: usize,
    push: ListenerPush,
    /// `is_hovered(&Hitbox, &Window) -> bool`.
    hovered: usize,
}

pub fn locate(index: &Index<'_>) -> Result<Symbols, String> {
    let logs = index
        .literal(b"phoenix-upload-logs")
        .one("native upload logs row")?;
    let hits = index.text(b"phoenix-upload-logs");
    let [hit] = hits.as_slice() else {
        return Err("upload logs label is ambiguous".into());
    };
    let anchor = index
        .loads_of(*hit..*hit + 1)
        .into_iter()
        .find(|(site, _)| (logs.start..logs.end).contains(site))
        .map(|(site, _)| site)
        .ok_or("upload logs label load missing")?;
    let calls = logs.calls_at();
    let steps = logs.steps();
    let mut runs = HashMap::<[usize; 3], (usize, usize)>::new();
    for (at, window) in calls.windows(3).enumerate() {
        let before = at
            .checked_sub(1)
            .map_or(logs.start, |previous| calls[previous].0);
        if let Some(location) = steps
            .iter()
            .filter(|step| (before..window[0].0).contains(&step.at))
            .find_map(|step| match step.op {
                Op::Addr { target, .. } if index.location_at(target).is_some() => Some(target),
                _ => None,
            })
        {
            runs.entry([window[0].1, window[1].1, window[2].1])
                .or_insert((0, location))
                .0 += 1;
        }
    }
    let runs = runs
        .into_iter()
        .filter(|(_, (count, _))| *count >= 2)
        .collect::<Vec<_>>();
    let [([div_new, div_flex, div_flex_col], (_, caller_loc))] = runs.as_slice() else {
        return Err("native column constructors are ambiguous".into());
    };
    let rows = calls
        .iter()
        .filter(|(site, _)| *site > anchor)
        .filter_map(|(_, target)| {
            let function = index.func(*target).ok()?;
            let calls = function.calls();
            (calls.first() == Some(div_new) && calls.iter().take(4).any(|call| call == div_flex))
                .then_some(*target)
        })
        .collect::<Vec<_>>();
    let [action_row] = rows.as_slice() else {
        return Err("native text row constructor is ambiguous".into());
    };
    let row = index.func(*action_row)?.calls();
    let second = row
        .iter()
        .skip(1)
        .position(|call| call == div_new)
        .ok_or("text row has no second column")?
        + 1;
    if second < 4 {
        return Err("native text column changed".into());
    }
    let div_child_div = row[second - 1];
    let text_block = row[second - 4];
    if !row[second..].contains(&div_child_div) {
        return Err("native child builder changed".into());
    }
    let mut ranked = HashMap::<usize, usize>::new();
    for site in index.func(*action_row)?.flat_call_sites() {
        if let Some(next) = index
            .function(site)
            .and_then(|function| function.calls_at().into_iter().find(|(at, _)| *at > site))
        {
            *ranked.entry(next.1).or_default() += 1;
        }
    }
    let mut ranked = ranked
        .into_iter()
        .map(|(address, count)| (count, address))
        .collect::<Vec<_>>();
    ranked.sort_unstable_by(|a, b| b.cmp(a));
    let div_into_any = match ranked.as_slice() {
        [(first, address), (next, _), ..] if first > next => *address,
        [(_, address)] => *address,
        _ => return Err("native element conversion is ambiguous".into()),
    };
    for (name, address) in [
        ("Div::new", *div_new),
        ("Div::flex", *div_flex),
        ("Div::flex_col", *div_flex_col),
        ("Div::into_any", div_into_any),
    ] {
        Abi::sret(&[Ptr]).check(index, name, address)?;
    }
    Abi::sret(&[Ptr, Ptr]).check(index, "Div::child", div_child_div)?;
    Abi::sret(&[Ptr, Ptr]).check(index, "native TextBlock", text_block)?;
    for address in [*div_new, div_child_div, text_block] {
        let slot = index.isa.slot().ok_or("native return slot missing")?;
        let extent = constructor_extent(index, address, &[(slot, 0)], 2)?;
        if extent == 0 || extent > layout::DIV_CAP {
            return Err(format!(
                "native text constructor writes {extent} bytes; buffer is {}",
                layout::DIV_CAP
            ));
        }
    }
    let child = index.func(div_child_div)?;
    let mut children = Vec::new();
    let parent = index
        .isa
        .slot_arg(0)
        .ok_or("native parent argument missing")?;
    let first = index.isa.arg(0).ok_or("native child argument missing")?;
    let steps = child.steps();
    flow::follow(index.isa, &steps, parent, |step, holds| {
        if let Op::Offset { reg, base, offset } = step.op
            && reg == first
            && holds(base)
            && offset > 0
            && (offset as usize + 24) <= layout::DIV_CAP
            && let Some(callee) = steps
                .iter()
                .skip_while(|next| next.at <= step.at)
                .take_while(|next| !matches!(next.op, Op::Branch(_) | Op::Jump(_)))
                .find_map(|next| match next.op {
                    Op::Call(callee) => Some(callee),
                    _ => None,
                })
        {
            children.push((callee, offset as usize));
        }
    });
    children.sort_unstable();
    children.dedup();
    let [(div_push_any, children_offset)] = children.as_slice() else {
        return Err("native child element push is ambiguous".into());
    };
    Abi::plain(&[Ptr, Ptr]).check(index, "native child element push", *div_push_any)?;
    // The block builds and adds a title, then a muted description, so the call
    // it repeats first adds text, and the one before the repeat builds the
    // description.
    let block = index.func(text_block)?.calls();
    let (text_muted, child_text) = block
        .iter()
        .enumerate()
        .find_map(|(at, call)| {
            let again = at + 1 + block[at + 1..].iter().position(|other| other == call)?;
            Some((block[again - 1], *call))
        })
        .ok_or("native text missing from the text block")?;
    Abi::sret(&[Ptr]).check(index, "muted text", text_muted)?;
    Abi::sret(&[Ptr, Ptr]).check(index, "Div::child<Text>", child_text)?;
    let style = style::locate(index, *div_flex, *div_flex_col)
        .map_err(|error| eprintln!("[waveycord] Card styling unavailable ({error}); plain list."))
        .ok();
    let listen = style.as_ref().and_then(|style| {
        let [interactivity, base_style] = style.path();
        // The size only bounds where the listeners may sit.
        let div = DivLayout {
            size: layout::DIV_CAP,
            children: *children_offset,
            interactivity,
            interactivity_size: base_style + 8,
            base_style,
        };
        dismiss(index, &div)
            .map(|found| Listen {
                listeners: found.mouse_down_listeners,
                push: found.listener_push,
                hovered: found.hitbox_is_hovered,
            })
            .map_err(|error| eprintln!("[waveycord] Page clicks unavailable ({error})."))
            .ok()
    });
    Ok(Symbols {
        caller_loc: *caller_loc,
        div_new: *div_new,
        div_flex: *div_flex,
        div_flex_col: *div_flex_col,
        div_child_div,
        div_into_any,
        text_block,
        div_push_any: *div_push_any,
        text_muted,
        child_text,
        children_offset: *children_offset,
        style,
        listen,
        controls: controls(index, &logs, anchor, *action_row)
            .map_err(|error| eprintln!("[waveycord] Native controls unavailable ({error})."))
            .ok(),
    })
}

fn controls(
    index: &Index<'_>,
    logs: &Func<'_>,
    anchor: usize,
    action_row: usize,
) -> Result<Controls, String> {
    const SWITCH: &[u8] = b"mana_gpui::components::switch::SwitchIndicator";
    let calls = logs
        .calls_at()
        .into_iter()
        .filter(|&(site, _)| site > anchor)
        .map(|(_, callee)| callee)
        .take_while(|&callee| callee != action_row)
        .collect::<Vec<_>>();
    let (&button_new, setters) = calls.split_first().ok_or("button builder missing")?;
    // `on_click` stores the boxed handler, then the address of its vtable.
    let stores_handler = |callee: usize| {
        let steps = index.func(callee).ok()?.flat_steps();
        steps
            .windows(2)
            .find_map(|pair| match (pair[0].op, pair[1].op) {
                (
                    Op::Addr { reg, target },
                    Op::Store {
                        value: Value::Reg(value),
                        offset,
                        size: 8,
                        ..
                    },
                ) if value == reg
                    && offset > 8
                    && index
                        .image
                        .read_usize(target + 0x28)
                        .is_some_and(|call| index.image.is_code(call)) =>
                {
                    usize::try_from(offset - 8).ok()
                }
                _ => None,
            })
    };
    let on_click = setters
        .iter()
        .find_map(|&callee| stores_handler(callee))
        .ok_or("button click handler missing")?;
    // A new button has no handler, so ours replaces nothing.
    let starts_empty = index.func(button_new)?.steps().iter().any(
        |step| matches!(step.op, Op::Store { offset, size: 8, .. } if offset == on_click as isize),
    );
    if !starts_empty {
        return Err("button handler field changed".into());
    }
    let switch_into_any = index
        .literal(SWITCH)
        .iter()
        .max_by_key(|function| function.callers().iter().count())
        .ok_or("switch missing")?
        .start;
    Abi::sret(&[Ptr, Scalar, Ptr]).check(index, "Button::new", button_new)?;
    Abi::sret(&[Ptr, Ptr, Ptr]).check(index, "ActionRow", action_row)?;
    Abi::sret(&[Ptr]).check(index, "SwitchIndicator::into_any", switch_into_any)?;
    Ok(Controls {
        button_new,
        on_click,
        action_row,
        switch_into_any,
    })
}

fn constructor_extent(
    index: &Index<'_>,
    address: usize,
    seeds: &[(Reg, isize)],
    depth: usize,
) -> Result<usize, String> {
    const BASE: isize = 1 << 40;
    let mut steps = index.func(address)?.flat_steps();
    let first = *steps.first().ok_or("empty native constructor")?;
    steps.splice(
        0..0,
        seeds
            .iter()
            .map(|&(reg, offset)| phoenix_sigs::index::Step {
                at: first.at.wrapping_sub(1),
                len: 0,
                op: Op::Offset {
                    reg,
                    base: index.isa.sp(),
                    offset: BASE + offset,
                },
                writeback: None,
                writes: 0,
                ..first
            }),
    );
    let mut extent = 0;
    let mut nested = Vec::new();
    flow::walk(index.isa, &steps, |_, step, registers| {
        let offset = |reg: Reg| match registers[reg as usize] {
            flow::Val::Stack(at) if at >= BASE / 2 => Some(at - BASE),
            _ => None,
        };
        let store = match step.op {
            Op::Store {
                base,
                offset: at,
                size,
                ..
            }
            | Op::VecStore {
                base,
                offset: at,
                size,
                ..
            } => Some((base, at, size as usize)),
            Op::StorePair {
                base,
                offset: at,
                size,
                ..
            }
            | Op::VecStorePair {
                base,
                offset: at,
                size,
                ..
            } => Some((base, at, size as usize * 2)),
            _ => None,
        };
        if let Some((base, at, size)) = store
            && let Some(at) = offset(base).and_then(|base| usize::try_from(base + at).ok())
        {
            extent = extent.max(at.saturating_add(size));
        }
        if flow::calls(step) {
            if let (Some(dest), Some(len)) = (index.isa.arg(0), index.isa.arg(2))
                && let Some(at) = offset(dest).and_then(|at| usize::try_from(at).ok())
                && let flow::Val::Imm(bytes) = registers[len as usize]
            {
                extent = extent.max(at.saturating_add(bytes as usize));
            } else if depth > 0
                && let Op::Call(callee) = step.op
            {
                let seeds = (0..32)
                    .filter(|&reg| reg != index.isa.sp())
                    .filter_map(|reg| offset(reg).map(|at| (reg, at)))
                    .collect::<Vec<_>>();
                if !seeds.is_empty() {
                    nested.push((callee, seeds));
                }
            }
        }
    });
    for (callee, seeds) in nested {
        extent = extent.max(constructor_extent(index, callee, &seeds, depth - 1)?);
    }
    Ok(extent)
}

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
pub struct Div([u8; layout::DIV_CAP]);

/// Room for a Mana component before it goes into an element.
#[repr(C, align(16))]
pub struct Button([u8; layout::SCRATCH_CAP]);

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
    #[cfg(target_arch = "aarch64")]
    let symbols = {
        let mut symbols = symbols;
        for address in [
            &mut symbols.div_new,
            &mut symbols.div_flex,
            &mut symbols.div_flex_col,
            &mut symbols.div_child_div,
            &mut symbols.div_into_any,
            &mut symbols.text_block,
        ] {
            *address = phoenix_hook::image::sret_caller(*address)
                .ok_or("cannot allocate native ARM64 return-slot thunk")?;
        }
        symbols
    };
    SYMBOLS
        .set(symbols)
        .map_err(|_| "UI already initialized".into())
}

fn chain(address: usize, mut div: Div) -> Div {
    let mut out = Div([0; layout::DIV_CAP]);
    unsafe { std::mem::transmute::<usize, ChainFn>(address)(&mut out, &mut div) };
    out
}

fn text(symbols: &Symbols, title: &'static str, description: &'static str) -> Div {
    let mut out = Div([0; layout::DIV_CAP]);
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
    let mut out = Div([0; layout::DIV_CAP]);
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
    let mut div = Div([0; layout::DIV_CAP]);
    unsafe {
        std::mem::transmute::<usize, NewFn>(symbols.div_new)(
            &mut div,
            symbols.caller_loc as *const c_void,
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

/// `Div::into_any`, and where a `Div` keeps what a dialog's locators need.
pub fn div_layout() -> Option<(usize, DivLayout)> {
    let symbols = SYMBOLS.get()?;
    symbols.listen.as_ref()?;
    let [interactivity, base_style] = symbols.style.as_ref()?.path();
    Some((
        symbols.div_into_any,
        DivLayout {
            size: layout::DIV_CAP,
            children: symbols.children_offset,
            interactivity,
            interactivity_size: base_style + 8,
            base_style,
        },
    ))
}

/// Discord's button, running `handler` when clicked.
pub fn button(id: &'static str, label: &'static str, handler: &'static Handler) -> Option<Button> {
    let controls = SYMBOLS.get()?.controls.as_ref()?;
    let mut button = Button([0; layout::SCRATCH_CAP]);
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
        match listen.push {
            ListenerPush::Call(push) => {
                std::mem::transmute::<usize, unsafe extern "C" fn(*mut usize, usize, usize)>(push)(
                    listeners, data, vtable,
                );
            }
            ListenerPush::Grow(grow) => {
                let length = listeners.add(2).read();
                if length == listeners.read() {
                    std::mem::transmute::<usize, unsafe extern "C" fn(*mut usize)>(grow)(listeners);
                }
                let slots = listeners.add(1).cast::<*mut [usize; 2]>().read();
                slots.add(length).write([data, vtable]);
                listeners.add(2).write(length + 1);
            }
        }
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

/// Puts `line` under the message row in `row`: Mana's muted text, italic, half a
/// line below the message's text where it is `spaced`.
///
/// # Safety
/// `row` is a live rendered `AnyElement`, on Discord's render thread.
pub unsafe fn accessory(row: *mut c_void, line: &'static str, spaced: bool) {
    let Some(symbols) = SYMBOLS.get() else {
        return;
    };
    let Some(style) = &symbols.style else {
        return;
    };
    let note = styled(style, element(symbols), |pen| {
        // Lines the note up with the message's text.
        pen.padding_left(4.5);
        if spaced {
            pen.padding_top(0.5);
        }
        pen.italic();
    });
    let mut root = column(symbols);
    unsafe {
        let mut native = Button([0; layout::SCRATCH_CAP]);
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Button, *const SharedString) -> *mut Button,
        >(symbols.text_muted)(&mut native, &SharedString::new(line));
        let mut parent = note;
        let mut note = Div([0; layout::DIV_CAP]);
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
            symbols.div_push_any,
        )(
            parent.0.as_mut_ptr().add(symbols.children_offset).cast(),
            child,
        );
    }
}

/// HideMedia's keywords in one of Discord's settings rows, with its button.
fn keywords_row(symbols: &Symbols) -> Option<Div> {
    let controls = symbols.controls.as_ref()?;
    let mut button = button("waveycord-keywords-edit", "Edit", &EDIT)?;
    let mut row = Div([0; layout::DIV_CAP]);
    // SAFETY: Discord's own row builder, which takes all three.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(
                *mut Div,
                *const SharedString,
                *const SharedString,
                *mut Button,
            ) -> *mut Div,
        >(controls.action_row)(
            &mut row,
            &SharedString::new("HideMedia Keywords"),
            &SharedString::new(keywords_line()),
            &mut button,
        );
    }
    Some(row)
}

/// The keywords as text that lives on, leaked once per change.
fn keywords_line() -> &'static str {
    static LINE: Mutex<&'static str> = Mutex::new("");
    let keywords = hide_media::keywords();
    let line = if keywords.is_empty() {
        "Automatically hide media in messages containing these words.".to_owned()
    } else {
        keywords
    };
    let mut shown = LINE.lock().unwrap_or_else(PoisonError::into_inner);
    if *shown != line {
        *shown = Box::leak(line.into_boxed_str());
    }
    *shown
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
            &mut element,
            &mut switch,
            symbols.caller_loc as *const c_void,
        );
        push_any(symbols, &mut holder, &raw mut element);
    }
    holder
}

/// A plugin's name and description beside its switch.
fn plugin_row(symbols: &Symbols, style: &Style, plugin: &Plugin, description: &'static str) -> Div {
    let words = styled(style, column(symbols), |pen| pen.share());
    let words = push(symbols, words, text(symbols, plugin.name, description));
    let toggles = plugin.id == hide_media::PLUGIN.id && hide_media::ready();
    let on = plugin.required || toggles && hide_media::enabled();
    let mut control = switch(symbols, style, plugin.id, on, !toggles);
    if toggles {
        control = listen(symbols, control, 1, &SWITCH_PRESS);
    }
    let row = styled(style, element(symbols), |pen| {
        pen.share();
        pen.gap(0.75);
        pen.align_items(ALIGN_FLEX_START);
    });
    push(symbols, push(symbols, row, words), control)
}

fn descriptions() -> &'static [&'static str] {
    static DESCRIPTIONS: OnceLock<Vec<&'static str>> = OnceLock::new();
    DESCRIPTIONS.get_or_init(|| {
        PLUGINS
            .iter()
            .map(|plugin| {
                let status = if plugin.start.is_some() {
                    ""
                } else {
                    " Not available yet."
                };
                &*Box::leak(
                    format!(
                        "{}{status} By {}.",
                        plugin.description.trim_end_matches('.').to_owned() + ".",
                        plugin.author_names()
                    )
                    .into_boxed_str(),
                )
            })
            .collect()
    })
}

/// How plugins work, HideMedia's keywords and two columns of plugins.
fn catalog(symbols: &Symbols, style: &Style, mut root: Div) -> Div {
    root = push(
        symbols,
        root,
        text(
            symbols,
            "Plugin Management",
            "Press a plugin's switch to turn it on or off. Experiments is required, and \
             dimmed plugins are not available yet.",
        ),
    );
    if hide_media::ready()
        && modal::ready()
        && let Some(row) = keywords_row(symbols)
    {
        root = push(symbols, root, row);
    }
    root = push(symbols, root, text(symbols, "Plugins", ""));
    let mut grid = styled(style, column(symbols), |pen| pen.gap(1.0));
    for (plugins, descriptions) in PLUGINS.chunks(2).zip(descriptions().chunks(2)) {
        let mut row = styled(style, element(symbols), |pen| pen.gap(1.0));
        for (plugin, description) in plugins.iter().zip(descriptions) {
            row = push(
                symbols,
                row,
                plugin_row(symbols, style, plugin, description),
            );
        }
        if plugins.len() == 1 {
            let spacer = styled(style, element(symbols), |pen| pen.share());
            row = push(symbols, row, spacer);
        }
        grid = push(symbols, grid, row);
    }
    push(symbols, root, grid)
}

// SAFETY: called only with Discord's live AnyElement return slot, on its render thread.
pub unsafe fn render(out: *mut c_void, native: *mut AnyElement, window: *const c_void) {
    PAGE.set(unsafe { messages::current_view(window.cast()) });
    let symbols = SYMBOLS.get().unwrap();
    let mut root = column(symbols);
    if let Some(style) = &symbols.style {
        root = styled(style, root, |pen| pen.gap(1.0));
    }
    root = push(
        symbols,
        root,
        text(symbols, "Waveycord", "Native Phoenix mod settings"),
    );
    if let Some(style) = &symbols.style {
        root = catalog(symbols, style, root);
    } else {
        for (plugin, description) in PLUGINS.iter().zip(descriptions()) {
            root = push(symbols, root, text(symbols, plugin.name, description));
        }
    }
    root = push(
        symbols,
        root,
        text(
            symbols,
            "Phoenix developer settings",
            "Original native controls; server-side permissions remain unchanged.",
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
