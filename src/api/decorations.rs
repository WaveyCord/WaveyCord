//! Adds icons after the name in a message.
use super::messages::{self, Message};
use crate::{
    engine::{
        find::{
            header::{self, Header},
            message::COUNTED,
        },
        hook,
        patch::{Patch, function},
    },
    guard,
    ui::{self, AnyElement},
};
use std::{
    ffi::c_void,
    sync::{
        Mutex, OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// An icon in a color of the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sign {
    /// The name of a Mana icon.
    pub icon: &'static str,
    /// In pixels.
    pub size: f32,
    /// The color's name, without `--`.
    pub color: &'static str,
    /// What it says when hovered, if anything.
    pub label: &'static str,
}

/// Gives the icons after the name in a message.
pub type Decorate = fn(&Message) -> Vec<Sign>;

/// `draw(out, &line, window, app) -> out`.
type DrawFn = unsafe extern "C" fn(*mut AnyElement, *const u8, usize, usize) -> *mut AnyElement;

static DECORATIONS: RwLock<Vec<Decorate>> = RwLock::new(Vec::new());
/// Whether any was drawn, which the terminal tells once.
static DRAWN: AtomicBool = AtomicBool::new(false);
static DRAW: OnceLock<DrawFn> = OnceLock::new();
/// Where a line keeps its message.
static MESSAGE: OnceLock<usize> = OnceLock::new();
/// Where Discord skips the part that has the icons, its `[skip, never]` bytes, and whether it still does.
static SKIPS: Mutex<Option<(usize, [u8; 2], bool)>> = Mutex::new(None);

pub fn ready() -> bool {
    DRAW.get().is_some()
}

pub fn add(decorate: Decorate) {
    DECORATIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(decorate);
}

/// Whether names have room for icons where Discord has nothing after them. It is only
/// called while Discord starts, or on its render thread.
pub fn everywhere(on: bool) {
    let mut skips = SKIPS.lock().unwrap_or_else(PoisonError::into_inner);
    let Some((at, patch, now)) = skips.as_mut().filter(|(_, _, skips)| *skips == on) else {
        return;
    };
    let [skip, never] = *patch;
    let (from, to) = if on { (skip, never) } else { (never, skip) };
    // SAFETY: the located jump, which is run where rows are built: on this thread. Either
    // way leads to what Discord does for an author with some of the parts.
    match unsafe { hook::byte(*at, from, to) } {
        Ok(()) => *now = !on,
        Err(error) => eprintln!("[waveycord] Icons only show after some names: {error}"),
    }
}

pub(crate) static PATCH: Patch<Header> = Patch {
    name: "Icons after names",
    find: |discord| {
        let messages = discord.messages()?;
        let shared = messages.id + COUNTED;
        let any = discord.ui()?.div_into_any;
        header::find(discord.index, messages.row, shared, any)
    },
    replacement: &[function(|found| found.draw, &DRAW, draw_detour)],
    ready: |found| {
        let _ = MESSAGE.set(found.message);
        *SKIPS.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((found.any, found.patch, true));
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn draw_detour(
    out: *mut AnyElement,
    line: *const u8,
    window: usize,
    app: usize,
) -> *mut AnyElement {
    // Read first, as drawing may use the line up.
    let shared = unsafe { line.add(*MESSAGE.wait()).cast::<*const c_void>().read() };
    let id = unsafe { messages::shared_id(shared) };
    let given = unsafe { DRAW.wait()(out, line, window, app) };
    if guard::allowed(guard::Part::Names) {
        let _ = std::panic::catch_unwind(|| {
            let Some(message) = id.and_then(messages::get) else {
                return;
            };
            let decorations = DECORATIONS.read().unwrap_or_else(PoisonError::into_inner);
            for decorate in decorations.iter() {
                let signs = decorate(&message);
                if !signs.is_empty() {
                    guard::acting(guard::Part::Names);
                    // SAFETY: the live element that was just drawn.
                    unsafe { ui::signs_after(out, &signs, message.id) };
                    if !DRAWN.swap(true, Ordering::Relaxed) {
                        eprintln!("[waveycord] Icons drawn after a name.");
                    }
                }
            }
        });
    }
    given
}
