//! Adds badges to profiles, before Discord's own.
use super::decorations::Sign;
use crate::{
    engine::{find::badges::Badges, hook},
    guard,
    ui::{self, AnyElement},
};
use std::sync::{
    OnceLock, PoisonError, RwLock,
    atomic::{AtomicBool, Ordering},
};

/// Gives the badges of the person with an id.
pub type Badge = fn(u64) -> Vec<Sign>;

/// `draw(out, name, length, _, _, panel, row, app) -> out`.
type DrawFn = unsafe extern "C" fn(
    *mut AnyElement,
    usize,
    usize,
    usize,
    usize,
    *const u8,
    usize,
    usize,
) -> *mut AnyElement;

static BADGES: RwLock<Vec<Badge>> = RwLock::new(Vec::new());
/// Whether any was drawn, which the terminal tells once.
static DRAWN: AtomicBool = AtomicBool::new(false);
static DRAW: OnceLock<(DrawFn, usize)> = OnceLock::new();

pub fn add(badge: Badge) {
    BADGES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(badge);
}

pub(super) fn install(found: Badges) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // located function does and forwards it.
    unsafe {
        let original = hook::entry(found.draw, draw_detour as *const () as usize)?;
        let draw = std::mem::transmute::<usize, DrawFn>(original);
        let _ = DRAW.set((draw, found.person));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn draw_detour(
    out: *mut AnyElement,
    name: usize,
    length: usize,
    third: usize,
    fourth: usize,
    panel: *const u8,
    row: usize,
    app: usize,
) -> *mut AnyElement {
    let (draw, person) = DRAW.wait();
    let person = unsafe { panel.add(*person).cast::<u64>().read() };
    let given = unsafe { draw(out, name, length, third, fourth, panel, row, app) };
    if guard::allowed(guard::Part::Badges) {
        let _ = std::panic::catch_unwind(|| {
            let badges = BADGES.read().unwrap_or_else(PoisonError::into_inner);
            let signs: Vec<Sign> = badges.iter().flat_map(|badge| badge(person)).collect();
            if signs.is_empty() {
                return;
            }
            guard::acting(guard::Part::Badges);
            // SAFETY: what was just drawn, which may be nothing.
            unsafe { ui::signs_before(out, &signs) };
            if !DRAWN.swap(true, Ordering::Relaxed) {
                eprintln!("[waveycord] Badges drawn in a profile.");
            }
        });
    }
    given
}
