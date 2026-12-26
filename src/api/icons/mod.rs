//! Discord's Mana icons and our own, which all of its components can show.
//!
//! Discord has a table of its icons, and one place that gives their drawings. It gets a
//! longer table, and is given the drawings of ours.
mod shapes;
#[cfg(test)]
mod tests;

use super::http::memory::HEAP;
use crate::engine::{
    find::icons::{Entry, Layer, Table},
    hook,
    patch::{Patch, function},
};
use shapes::SHAPES;
use std::{
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// `load(out, assets, path, length) -> out`, whose result is a `Vec` of bytes for one that
/// is found.
type LoadFn =
    unsafe extern "C" fn(*mut [usize; 3], *const c_void, *const u8, usize) -> *mut [usize; 3];

static NAMES: OnceLock<Vec<String>> = OnceLock::new();
/// Whether ours follow Discord's in the table.
static ADDED: AtomicBool = AtomicBool::new(false);
static LOAD: OnceLock<LoadFn> = OnceLock::new();

/// Discord's id for the icon `name`: a Mana icon, or one of ours.
pub(crate) fn icon(name: &str) -> Option<u16> {
    let names = NAMES.get()?;
    let theirs = names.iter().position(|icon| icon == name);
    let ours = || {
        let at = SHAPES.iter().position(|shape| shape.name == name)?;
        ADDED.load(Ordering::Acquire).then_some(names.len() + at)
    };
    let at = theirs.or_else(ours)?;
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

pub(super) static NAMED: Patch<Vec<String>> = Patch {
    name: "Discord's icons",
    plugins: &["every plugin"],
    required: true,
    find: |discord| Ok(discord.icons()?.names.clone()),
    ready: |names| {
        let _ = NAMES.set(names);
        Ok(())
    },
    ..Patch::BASE
};

pub(super) static OURS: Patch<Table> = Patch {
    name: "Our own icons",
    plugins: &["every plugin"],
    find: |discord| discord.icons()?.table.clone(),
    replacement: &[function(|table| table.load, &LOAD, load_detour)],
    ready: |table| {
        let theirs = NAMES.get().map_or(0, Vec::len);
        // SAFETY: Discord's threads have not started. The table is the located one, kept
        // for good, and has a place for each name.
        unsafe {
            let theirs = std::slice::from_raw_parts(table.entries as *const Entry, theirs);
            let all = theirs.iter().copied().chain(SHAPES.iter().map(entry));
            let all = &*Box::leak(all.collect::<Box<[_]>>());
            hook::words(&[
                (table.head, all.as_ptr().addr()),
                (table.head + size_of::<usize>(), all.len()),
            ])?;
        }
        ADDED.store(true, Ordering::Release);
        Ok(())
    },
    ..Patch::BASE
};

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
