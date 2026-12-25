//! Discord's Mana icons and our own, which all of its components can show.
//!
//! Discord has a table of its icons, and one place that gives their drawings. It gets a
//! longer table, and is given the drawings of ours.
mod shapes;
#[cfg(test)]
mod tests;

use super::http::memory::HEAP;
use crate::engine::{
    find::icons::{Entry, Icons, Layer},
    hook,
};
use shapes::SHAPES;
use std::{ffi::c_void, sync::OnceLock};

/// `load(out, assets, path, length) -> out`, whose result is a `Vec` of bytes for one that
/// is found.
type LoadFn =
    unsafe extern "C" fn(*mut [usize; 3], *const c_void, *const u8, usize) -> *mut [usize; 3];

static NAMES: OnceLock<Vec<String>> = OnceLock::new();
static LOAD: OnceLock<LoadFn> = OnceLock::new();

/// Discord's id for the icon `name`: a Mana icon, or one of ours.
pub(crate) fn icon(name: &str) -> Option<u16> {
    let at = NAMES.get()?.iter().position(|icon| icon == name)?;
    u16::try_from(at).ok()
}

/// What Discord asks for the drawing of one of our own icons by.
pub(crate) fn path(name: &str) -> Option<&'static str> {
    let ours = SHAPES.iter().find(|shape| shape.name == name);
    ours.map(|shape| shape.path)
}

/// The same for the toolbar over a message, the menus and the chat bar. Discord crashed when
/// that toolbar had one of ours, so these get the Mana icon that comes closest.
pub(crate) fn mana_icon(name: &str) -> Option<u16> {
    let ours = SHAPES.iter().find(|shape| shape.name == name);
    icon(ours.map_or(name, |shape| shape.stand_in))
}

pub(super) fn install(found: Icons) -> Result<(), String> {
    let Icons { mut names, table } = found;
    let ours = table.and_then(|table| {
        // SAFETY: Discord's threads have not started, and the detour has the signature of
        // what it takes the place of. The table is the located one, kept for good.
        unsafe {
            let original = hook::entry(table.load, load_detour as *const () as usize)?;
            let _ = LOAD.set(std::mem::transmute::<usize, LoadFn>(original));
            let theirs = std::slice::from_raw_parts(table.entries as *const Entry, names.len());
            let all = theirs.iter().copied().chain(SHAPES.iter().map(entry));
            let all = &*Box::leak(all.collect::<Box<[_]>>());
            hook::words(&[
                (table.head, all.as_ptr().addr()),
                (table.head + size_of::<usize>(), all.len()),
            ])
        }
    });
    if ours.is_ok() {
        names.extend(SHAPES.iter().map(|shape| shape.name.to_owned()));
    }
    let _ = NAMES.set(names);
    ours
}

/// The entry of one of ours, which fills its 24 by 24 square.
fn entry(shape: &shapes::Shape) -> Entry {
    const SIZE: f32 = 24.0;
    static ORDER: [u8; 1] = [0];
    let layer = &*Box::leak(Box::new(Layer {
        color: [0; 3],
        path: [shape.path.as_ptr().addr(), shape.path.len()],
        rest: 0,
    }));
    Entry {
        name: [shape.name.as_ptr().addr(), shape.name.len()],
        layers: [std::ptr::from_ref(layer).addr(), 1],
        order: [ORDER.as_ptr().addr(), ORDER.len()],
        bounds: [0.0, 0.0, SIZE, SIZE],
        size: [SIZE; 2],
        whole: 0,
    }
}

unsafe extern "C" fn load_detour(
    out: *mut [usize; 3],
    assets: *const c_void,
    path: *const u8,
    length: usize,
) -> *mut [usize; 3] {
    // SAFETY: Discord's own text, and a result that it takes over from its own allocator.
    unsafe {
        let asked = (!path.is_null()).then(|| std::slice::from_raw_parts(path, length));
        let shape = SHAPES
            .iter()
            .find(|shape| asked == Some(shape.path.as_bytes()));
        if let (Some(shape), Some(heap)) = (shape, HEAP.get()) {
            let bytes = shape.drawing.as_bytes();
            let room = heap.room::<u8>(bytes.len());
            room.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            out.write([bytes.len(), room.addr(), bytes.len()]);
            return out;
        }
        LOAD.wait()(out, assets, path, length)
    }
}
