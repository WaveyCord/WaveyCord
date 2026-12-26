//! Adds a line that counts to the panel of a voice connection, below its channel.
use super::views::{self, Node};
use crate::{
    engine::{
        find::voice::{self, Voice},
        patch::{Patch, call, function, keep},
    },
    guard,
    ui::SharedString,
};
use std::{
    cell::Cell,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// What a line says, and the time that it counts from, in milliseconds.
pub struct Clock {
    pub since: u64,
    pub text: String,
}

/// Gives the line, if there is one for now. It is asked again every second.
pub type Line = fn() -> Option<Clock>;

type PanelFn = unsafe extern "C" fn(
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> usize;
type ChildFn = unsafe extern "C" fn(Node, Node) -> Node;
type ClientFn = unsafe extern "C" fn(usize, usize) -> usize;
type TickFn = unsafe extern "C" fn(usize, *const Id, u64, u8, usize, usize) -> Seconds;

/// The id of what counts, a number and a name.
#[repr(C)]
struct Id {
    kind: u8,
    number: u64,
    name: SharedString,
}

/// An `Option<u64>`, as it is given back.
#[repr(C)]
struct Seconds {
    any: u64,
    number: u64,
}

static LINE: OnceLock<Line> = OnceLock::new();
static PANEL: OnceLock<PanelFn> = OnceLock::new();
static CHILD: OnceLock<ChildFn> = OnceLock::new();
static CLIENT: OnceLock<ClientFn> = OnceLock::new();
static TICK: OnceLock<TickFn> = OnceLock::new();
static MONO: OnceLock<u32> = OnceLock::new();

thread_local! {
    /// The line for the panel that is being drawn, until it is in it.
    static NEXT: Cell<Option<String>> = const { Cell::new(None) };
}

pub fn ready() -> bool {
    PANEL.get().is_some()
}

/// Shows `line` below the channel. The first one stays.
pub fn below_channel(line: Line) {
    let _ = LINE.set(line);
}

pub(super) static PATCH: Patch<Voice> = Patch {
    name: "The panel of a voice connection",
    plugins: &["CallTimer"],
    find: |discord| voice::find(discord.index, discord.nodes()?),
    replacement: &[
        keep(|found| found.client, &CLIENT),
        keep(|found| found.tick, &TICK),
        call(|found| found.line, &CHILD, child_detour),
        function(|found| found.panel, &PANEL, panel_detour),
    ],
    ready: |found| {
        let _ = MONO.set(found.mono);
        Ok(())
    },
    ..Patch::BASE
};

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn panel_detour(
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    window: usize,
    context: usize,
) -> usize {
    let clock = std::panic::catch_unwind(|| {
        let line = LINE.get().filter(|_| guard::allowed(guard::Part::Voice))?;
        line()
    });
    if let Ok(Some(clock)) = clock {
        guard::acting(guard::Part::Voice);
        // SAFETY: while the view that this is in is drawn, with its window and context.
        unsafe { tick(clock.since, window, context) };
        NEXT.set(Some(clock.text));
    }
    let node = unsafe { PANEL.wait()(a, b, c, d, e, f, g, h, i, window, context) };
    NEXT.set(None);
    node
}

/// Has the view that is being drawn drawn again when the seconds since `since` change.
unsafe fn tick(since: u64, window: usize, context: usize) {
    const NUMBERED: u8 = 5;
    const {
        assert!(size_of::<Id>() == 0x28);
    }
    let id = Id {
        kind: NUMBERED,
        number: 0,
        name: SharedString::new("waveycord-voice-clock"),
    };
    // SAFETY: as Discord does for its own clocks. The id has a static name, which owns
    // nothing.
    unsafe {
        let client = CLIENT.wait()(window, context);
        TICK.wait()(client, &id, since, 0, window, context);
    }
}

unsafe extern "C" fn child_detour(parent: Node, line: Node) -> Node {
    let child = CHILD.wait();
    let parent = unsafe { child(parent, line) };
    let Some(text) = NEXT.take() else {
        return parent;
    };
    guard::acting(guard::Part::Voice);
    let made =
        std::panic::catch_unwind(|| unsafe { views::line(&text, *MONO.wait(), "text-subtle") });
    let Some(made) = made.ok().flatten() else {
        return parent;
    };
    static DRAWN: AtomicBool = AtomicBool::new(false);
    if !DRAWN.swap(true, Ordering::Relaxed) {
        eprintln!("[waveycord] A line drawn below a voice connection's channel.");
    }
    // SAFETY: both are live nodes, which this takes over.
    unsafe { child(parent, made) }
}
