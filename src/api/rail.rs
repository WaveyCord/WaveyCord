//! Adds buttons to the server list, below the one for direct messages.
use super::App;
use crate::{
    engine::{
        find::rail::{HOME, ITEM, Rail},
        hook,
    },
    guard,
    ui::{self, AnyElement},
};
use std::sync::{OnceLock, PoisonError, RwLock};

#[derive(Clone, Copy)]
pub struct Button {
    pub id: &'static str,
    pub label: &'static str,
    /// A color of the theme, without `--`.
    pub color: &'static str,
    /// Whether it is there for now.
    pub shown: fn() -> bool,
    pub click: fn(&App),
}

/// `draw(out, &rail, number, ..) -> out`.
type DrawFn = unsafe extern "C" fn(
    *mut AnyElement,
    *const u8,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> *mut AnyElement;

static BUTTONS: RwLock<Vec<Button>> = RwLock::new(Vec::new());
static DRAW: OnceLock<(DrawFn, usize)> = OnceLock::new();

pub fn ready() -> bool {
    DRAW.get().is_some()
}

pub fn add(button: Button) {
    BUTTONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(button);
}

pub(super) fn install(found: Rail) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // located function does and forwards it.
    unsafe {
        let original = hook::entry(found.draw, draw_detour as *const () as usize)?;
        let draw = std::mem::transmute::<usize, DrawFn>(original);
        let _ = DRAW.set((draw, found.items));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn draw_detour(
    out: *mut AnyElement,
    rail: *const u8,
    number: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
) -> *mut AnyElement {
    let (draw, items) = DRAW.wait();
    // SAFETY: the located list of the live rail.
    let home = unsafe {
        let [start, count] = rail.add(*items).cast::<[usize; 2]>().read();
        number < count && (start as *const u8).add(number * ITEM).cast::<u32>().read() == HOME
    };
    let given = unsafe { draw(out, rail, number, a3, a4, a5, a6, a7) };
    // SAFETY: an element starts with its address, and there being none with zero.
    let drawn = unsafe { out.cast::<usize>().read() } != 0;
    if home && drawn && guard::allowed(guard::Part::Rail) {
        let _ = std::panic::catch_unwind(|| {
            let buttons = BUTTONS.read().unwrap_or_else(PoisonError::into_inner);
            let shown = buttons.iter().filter(|button| (button.shown)());
            let shown = shown.copied().collect::<Vec<_>>();
            drop(buttons);
            if !shown.is_empty() {
                guard::acting(guard::Part::Rail);
                // SAFETY: the live element that was just drawn.
                unsafe { ui::below(out, &shown) };
            }
        });
    }
    given
}
