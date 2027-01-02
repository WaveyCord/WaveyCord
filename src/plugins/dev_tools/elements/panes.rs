//! Small text and panes that scroll, as Discord's own tools have them.
use crate::{
    engine::patch::{Patch, Symbol, keep, optional_keep},
    plugins::dev_tools::find::{Panes, panes},
    ui::{self, Div, SharedString},
};
use std::ffi::c_void;

/// Room for a box with more to it than most.
#[repr(C, align(16))]
struct Large([u8; 0x1000]);

impl Large {
    fn room() -> Box<Self> {
        Box::new(Self([0; 0x1000]))
    }
}

/// An `ElementId` that is a name.
#[repr(C)]
struct Name {
    kind: u64,
    name: SharedString,
    unused: u64,
}

/// A `core::panic::Location`, by which what scrolls is told apart.
#[repr(C)]
struct Place {
    file: &'static str,
    line: u32,
    column: u32,
}

type StyleFn = unsafe extern "C" fn(*mut Div, *mut Div, u32) -> *mut Div;
type TextFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut SharedString) -> *mut Div;
type NamedFn = unsafe extern "C" fn(*mut Large, *mut Div, *mut Name) -> *mut Large;
type ChainFn = unsafe extern "C" fn(*mut Large, *mut Large) -> *mut Large;
type ScrollFn = unsafe extern "C" fn(
    *mut Large,
    *mut Large,
    *mut c_void,
    *mut c_void,
    *const Place,
) -> *mut Large;
type ScrollFlagsFn = unsafe extern "C" fn(
    *mut Large,
    *mut Large,
    bool,
    bool,
    bool,
    *mut c_void,
    *mut c_void,
    *const Place,
) -> *mut Large;
type AddFn = unsafe extern "C" fn(*mut Large, *mut Large, *mut Div) -> *mut Large;
type PutFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut Large) -> *mut Div;

static STYLE: Symbol<StyleFn> = Symbol::new();
static TEXT: Symbol<TextFn> = Symbol::new();
static NAMED: Symbol<NamedFn> = Symbol::new();
static GROW: Symbol<ChainFn> = Symbol::new();
static LEAST: Symbol<ChainFn> = Symbol::new();
static SCROLL: Symbol<ScrollFn> = Symbol::new();
static SCROLL_FLAGS: Symbol<ScrollFlagsFn> = Symbol::new();
static ADD: Symbol<AddFn> = Symbol::new();
static FINISH: Symbol<ChainFn> = Symbol::new();
static PUT: Symbol<PutFn> = Symbol::new();

pub(crate) static PATCH: Patch<Panes> = Patch {
    name: "Panes that scroll",
    find: |discord| panes(discord.index),
    replacement: &[
        keep(|found| found.text_style, &STYLE),
        keep(|found| found.with_text, &TEXT),
        keep(|found| found.named, &NAMED),
        keep(|found| found.grow, &GROW),
        keep(|found| found.least, &LEAST),
        optional_keep(
            |found| (!found.scroll_flags).then_some(found.scroll),
            &SCROLL,
        ),
        optional_keep(
            |found| found.scroll_flags.then_some(found.scroll),
            &SCROLL_FLAGS,
        ),
        keep(|found| found.add, &ADD),
        keep(|found| found.finish, &FINISH),
        keep(|found| found.put, &PUT),
    ],
    ..Patch::BASE
};

/// `text` in one of Mana's styles and in `color`, as `0xRRGGBBAA`, on a line of its own.
pub(in super::super) fn text(text: &str, style: u32, color: u32) -> Option<Div> {
    let (dress, fill) = (STYLE.get()?, TEXT.get()?);
    let mut plain = ui::row(|pen| pen.no_shrink())?;
    let (mut dressed, mut out) = (Div::room(), Div::room());
    let mut text = SharedString::fresh(text);
    // SAFETY: Discord's own builders, each with room for what it makes, which take the rest.
    unsafe {
        dress(&raw mut dressed, &raw mut plain, style);
        ui::restyle(&raw mut dressed, |pen| pen.text_color(color));
        fill(&raw mut out, &raw mut dressed, &raw mut text);
    }
    Some(out)
}

/// Puts what is `inside` in `parent`, in a pane that has what room there is and scrolls.
/// `which` tells it from the others.
///
/// # Safety
/// `window` and `app` are the live ones of the current render.
pub(super) unsafe fn scrolling(
    which: usize,
    mut parent: Div,
    mut inside: Div,
    window: *mut c_void,
    app: *mut c_void,
) -> Option<Div> {
    static PLACES: [Place; 2] = [place(1), place(2)];
    const fn place(line: u32) -> Place {
        Place {
            file: "waveycord/panes.rs",
            line,
            column: 1,
        }
    }
    const NAMES: [&str; 2] = ["waveycord-pane-left", "waveycord-pane-right"];
    // Of its own height, or it would be squeezed until all of it fits.
    let mut pane = ui::full_column()?;
    // SAFETY: ours, until it is given away.
    unsafe { ui::restyle(&raw mut inside, |pen| pen.no_shrink()) };
    let mut name = Name {
        kind: 2,
        name: SharedString::new(NAMES[which]),
        unused: 0,
    };
    let (mut one, mut other) = (Large::room(), Large::room());
    let mut out = Div::room();
    // SAFETY: as for `text`.
    unsafe {
        NAMED.get()?(&raw mut *one, &raw mut pane, &raw mut name);
        GROW.get()?(&raw mut *other, &raw mut *one);
        LEAST.get()?(&raw mut *one, &raw mut *other);
        if let Some(scroll) = SCROLL_FLAGS.get() {
            scroll(
                &raw mut *other,
                &raw mut *one,
                false,
                false,
                true,
                window,
                app,
                &PLACES[which],
            );
        } else {
            SCROLL.get()?(&raw mut *other, &raw mut *one, window, app, &PLACES[which]);
        }
        ADD.get()?(&raw mut *one, &raw mut *other, &raw mut inside);
        FINISH.get()?(&raw mut *other, &raw mut *one);
        PUT.get()?(&raw mut out, &raw mut parent, &raw mut *other);
    }
    Some(out)
}
