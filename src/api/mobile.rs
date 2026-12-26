//! Tells whose status is drawn as a phone.
use crate::engine::{
    find::mobile::{self, Mobile},
    patch::{Patch, byte, function},
};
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

/// Discord then draws a phone for any status, but only for those that the detour says are
/// on one.
pub(super) static PATCH: Patch<Mobile> = Patch {
    name: "Phones in any color",
    plugins: &["PlatformIndicators"],
    find: |discord| mobile::find(discord.index),
    replacement: &[
        byte(
            |found| found.asks[0].0,
            |found| [found.asks[0].1, found.asks[0].2],
        ),
        byte(
            |found| found.asks[1].0,
            |found| [found.asks[1].1, found.asks[1].2],
        ),
        function(|found| found.online, &ONLINE, online_detour),
        function(|found| found.dot, &DOT, dot_detour),
    ],
    ..Patch::BASE
};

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
