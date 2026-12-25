//! Adds icons after the name in a message, after Vencord's `MessageDecorations`.
use super::messages::{self, Message};
use crate::{
    engine::{find::header::Header, hook},
    guard,
    ui::{self, AnyElement},
};
use std::{
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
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
}

/// Gives the icons after the name in a message.
pub type Decorate = fn(&Message) -> Vec<Sign>;

/// `draw(out, &line, window, app) -> out`.
type DrawFn = unsafe extern "C" fn(*mut AnyElement, *const u8, usize, usize) -> *mut AnyElement;

static DECORATIONS: RwLock<Vec<Decorate>> = RwLock::new(Vec::new());
static DRAW: OnceLock<(DrawFn, usize)> = OnceLock::new();

pub fn ready() -> bool {
    DRAW.get().is_some()
}

pub fn add(decorate: Decorate) {
    DECORATIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(decorate);
}

pub(super) fn install(found: Header) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // located function does and forwards it.
    unsafe {
        let original = hook::entry(found.draw, draw_detour as *const () as usize)?;
        let draw = std::mem::transmute::<usize, DrawFn>(original);
        let _ = DRAW.set((draw, found.message));
    }
    Ok(())
}

unsafe extern "C" fn draw_detour(
    out: *mut AnyElement,
    line: *const u8,
    window: usize,
    app: usize,
) -> *mut AnyElement {
    let (draw, message) = DRAW.wait();
    // Read first, as drawing may use the line up.
    let shared = unsafe { line.add(*message).cast::<*const c_void>().read() };
    let id = unsafe { messages::shared_id(shared) };
    let given = unsafe { draw(out, line, window, app) };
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
                    unsafe { ui::signs_after(out, &signs) };
                }
            }
        });
    }
    given
}
