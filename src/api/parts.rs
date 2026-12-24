//! Hides parts of messages that are not views of their own: the emojis in the
//! text, and stickers.
//!
//! Discord builds a message's text in one function that is given the message,
//! and each emoji in it through two others that are given a size. Emojis of a
//! hidden message get none, so they leave no gap. Stickers are drawn by a
//! function that is given the message's id.
use crate::engine::{
    find::content::{Emojis, Stickers},
    hook,
};
use crate::ui::{self, AnyElement};
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

type Word = usize;
type BodyFn = unsafe extern "C" fn(*const u8, Word, Word, Word, Word, Word, Word, Word) -> Word;
/// `emoji(out, source, text, size) -> out`, or the first two the other way around.
type EmojiFn = unsafe extern "C" fn(Word, Word, Word, f32) -> Word;
/// `sticker(out, context, message id, app, &sticker, &name, by value..) -> out`.
type StickerFn = unsafe extern "C" fn(
    *mut AnyElement,
    Word,
    u64,
    Word,
    Word,
    Word,
    *mut c_void,
    Word,
    Word,
) -> *mut AnyElement;
type DropFn = unsafe extern "C" fn(*mut c_void);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The emojis in a message's text.
    Emojis,
    Stickers,
}

/// Whether the message with this id goes without the part.
pub type Hide = fn(message: u64) -> bool;

static HIDES: RwLock<Vec<(Part, Hide)>> = RwLock::new(Vec::new());
static BODY: OnceLock<(BodyFn, usize)> = OnceLock::new();
static IMAGES: [OnceLock<EmojiFn>; 2] = [const { OnceLock::new() }; 2];
static STICKER: OnceLock<(StickerFn, DropFn)> = OnceLock::new();

thread_local! {
    /// Whether the message whose text is being built goes without its emojis.
    static BARE: Cell<bool> = const { Cell::new(false) };
}

/// Has `hide` decide, each time it draws, whether a message goes without `part`.
pub fn hide(part: Part, hide: Hide) {
    HIDES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push((part, hide));
}

fn hidden(part: Part, message: u64) -> bool {
    std::panic::catch_unwind(|| {
        HIDES
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .any(|(of, hide)| *of == part && hide(message))
    })
    .unwrap_or(false)
}

pub fn install_emojis(found: Emojis) -> Result<(), String> {
    let detours = [emoji_detour::<0> as EmojiFn, emoji_detour::<1>];
    // SAFETY: Discord's threads have not started; every detour has the ABI of
    // the located function it takes, and forwards.
    unsafe {
        for ((target, detour), slot) in found.images.into_iter().zip(detours).zip(&IMAGES) {
            let original = hook::entry(target, detour as usize)?;
            let _ = slot.set(std::mem::transmute::<usize, EmojiFn>(original));
        }
        let original = hook::entry(found.body, body_detour as *const () as usize)?;
        let _ = BODY.set((
            std::mem::transmute::<usize, BodyFn>(original),
            found.message,
        ));
    }
    Ok(())
}

pub fn install_stickers(found: Stickers) -> Result<(), String> {
    // SAFETY: as above.
    unsafe {
        let original = hook::entry(found.draw, sticker_detour as *const () as usize)?;
        let _ = STICKER.set((
            std::mem::transmute::<usize, StickerFn>(original),
            std::mem::transmute::<usize, DropFn>(found.drop),
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn body_detour(
    message: *const u8,
    a1: Word,
    a2: Word,
    a3: Word,
    a4: Word,
    a5: Word,
    a6: Word,
    a7: Word,
) -> Word {
    let (original, id) = BODY.wait();
    let bare = !message.is_null()
        && hidden(Part::Emojis, unsafe {
            message.add(*id).cast::<u64>().read_unaligned()
        });
    // A message may be built within another.
    let outer = BARE.replace(bare);
    let node = unsafe { original(message, a1, a2, a3, a4, a5, a6, a7) };
    BARE.set(outer);
    node
}

unsafe extern "C" fn emoji_detour<const KIND: usize>(
    out: Word,
    a1: Word,
    a2: Word,
    size: f32,
) -> Word {
    let size = if BARE.get() { 0.0 } else { size };
    unsafe { IMAGES[KIND].wait()(out, a1, a2, size) }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn sticker_detour(
    out: *mut AnyElement,
    a1: Word,
    message: u64,
    a3: Word,
    a4: Word,
    a5: Word,
    owned: *mut c_void,
    a7: Word,
    a8: Word,
) -> *mut AnyElement {
    let (original, drop) = STICKER.wait();
    unsafe {
        if hidden(Part::Stickers, message)
            && let Some(nothing) = ui::nothing()
        {
            // As the original would have, which takes it over.
            drop(owned);
            out.write(nothing);
            return out;
        }
        original(out, a1, message, a3, a4, a5, owned, a7, a8)
    }
}
