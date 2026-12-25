//! Tells whose status is drawn as a phone.
use crate::engine::{find::mobile::Mobile, hook};
use std::sync::{OnceLock, PoisonError, RwLock};

/// Whether someone, by id, is on a phone, whatever their status is.
pub type OnPhone = fn(u64) -> bool;

/// `online(store, id) -> bool`.
type OnlineFn = unsafe extern "C" fn(usize, u64) -> bool;
/// `dot(out, &size, status, mobile, typing) -> out`.
type DotFn = unsafe extern "C" fn(usize, usize, u8, bool, bool) -> usize;

static ASKED: RwLock<Vec<OnPhone>> = RwLock::new(Vec::new());
static ONLINE: OnceLock<OnlineFn> = OnceLock::new();
static DOT: OnceLock<DotFn> = OnceLock::new();

pub fn add(on_phone: OnPhone) {
    ASKED
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(on_phone);
}

pub(super) fn install(found: Mobile) -> Result<(), String> {
    // SAFETY: Discord's threads have not started. The bytes are of the located
    // instructions, which then draw a phone for any status, but only for those the
    // detour says are on one.
    unsafe {
        for (at, from, to) in found.asks {
            hook::byte(at, from, to)?;
        }
        let original = hook::entry(found.online, online_detour as *const () as usize)?;
        let _ = ONLINE.set(std::mem::transmute::<usize, OnlineFn>(original));
        let original = hook::entry(found.dot, dot_detour as *const () as usize)?;
        let _ = DOT.set(std::mem::transmute::<usize, DotFn>(original));
    }
    Ok(())
}

unsafe extern "C" fn online_detour(store: usize, person: u64) -> bool {
    if unsafe { ONLINE.wait()(store, person) } {
        return true;
    }
    std::panic::catch_unwind(|| {
        let asked = ASKED.read().unwrap_or_else(PoisonError::into_inner);
        asked.iter().any(|on_phone| on_phone(person))
    })
    .unwrap_or(false)
}

/// Draws a phone as for someone online, holes included. The color is not up to this.
unsafe extern "C" fn dot_detour(
    out: usize,
    size: usize,
    status: u8,
    mobile: bool,
    typing: bool,
) -> usize {
    const ONLINE: u8 = 0;
    let status = if mobile && !typing { ONLINE } else { status };
    unsafe { DOT.wait()(out, size, status, mobile, typing) }
}
