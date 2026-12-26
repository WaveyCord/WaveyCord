//! Hides parts of messages that are not views of their own: the emojis in the
//! text.
//!
//! Discord builds a message's text in one function that is given the message,
//! and each emoji in it through two others that are given a size. Emojis of a
//! hidden message get next to none, and so does the line of a message that has
//! nothing else, so they leave no gap.
//!
//! A chat row's text is built after the row, and its emojis are drawn later
//! still, by a callback the row gives its text. Which message a callback is of is
//! noted as the row gives it, and both ask that instead.
use crate::engine::{
    find::content::{Emojis, Rows},
    hook,
};
use crate::guard;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    sync::{
        OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

type Word = usize;
type BodyFn = unsafe extern "C" fn(*const u8, Word, Word, Word, Word, Word, Word, Word) -> Word;
/// `emoji(out, source, text, size) -> out`, or the first two the other way around.
type EmojiFn = unsafe extern "C" fn(Word, Word, Word, f32) -> Word;
/// What text is set in: its color, its size and its lines' height.
#[repr(C)]
#[derive(Clone, Copy)]
struct Font {
    color: [f32; 4],
    size: f32,
    line: f32,
}

/// `renderer(out, .., &settings, &font, .., size, last) -> out`. The last one is on the
/// stack and may be null.
type RendererFn =
    unsafe extern "C" fn(Word, Word, Word, *const u8, *const Font, Word, f32, Word) -> Word;
/// `draw(out, &callback, source, &emoji, window, app, size, last) -> out`. The last one is
/// on the stack.
type DrawFn = unsafe extern "C" fn(Word, Word, Word, Word, Word, Word, f32, Word) -> Word;
/// `give(out, settings, callback, table) -> out`.
type GiveFn = unsafe extern "C" fn(Word, Word, Word, Word) -> Word;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The emojis in a message's text.
    Emojis,
    /// The line the text takes up, for a message that is nothing but emojis.
    Line,
}

/// Too small to be seen. Nothing at all would mean the size of the text.
const NO_SIZE: f32 = 0.01;

/// Whether the message with this id goes without the part.
pub type Hide = fn(message: u64) -> bool;

static HIDES: RwLock<Vec<(Part, Hide)>> = RwLock::new(Vec::new());
static BODY: OnceLock<(BodyFn, usize)> = OnceLock::new();
static IMAGES: [OnceLock<EmojiFn>; 2] = [const { OnceLock::new() }; 2];
static ROWS: OnceLock<Rows> = OnceLock::new();
static RENDERER: OnceLock<RendererFn> = OnceLock::new();
static DRAW: OnceLock<DrawFn> = OnceLock::new();
static GIVE: OnceLock<GiveFn> = OnceLock::new();

thread_local! {
    /// Whether the message whose text is being built goes without its emojis.
    static BARE: Cell<bool> = const { Cell::new(false) };
    /// Whether that text is to take up no line either.
    static FLAT: Cell<bool> = const { Cell::new(false) };
    /// The message each row's callback is of. One that is dropped leaves its
    /// address to a later one, which takes its place here too.
    static CALLBACKS: RefCell<HashMap<usize, u64>> = RefCell::default();
}

/// Has `hide` decide, each time it draws, whether a message goes without `part`.
pub fn hide(part: Part, hide: Hide) {
    HIDES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push((part, hide));
}

fn hidden(part: Part, message: u64) -> bool {
    if !guard::allowed(guard::Part::Emojis) {
        return false;
    }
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
        let rows = ROWS.get_or_init(|| found.rows);
        let original = hook::entry(rows.draw, draw_detour as *const () as usize)?;
        let _ = DRAW.set(std::mem::transmute::<usize, DrawFn>(original));
        let original = hook::entry(rows.give, give_detour as *const () as usize)?;
        let _ = GIVE.set(std::mem::transmute::<usize, GiveFn>(original));
        let original = hook::entry(rows.renderer, renderer_detour as *const () as usize)?;
        let _ = RENDERER.set(std::mem::transmute::<usize, RendererFn>(original));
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
    let id =
        (!message.is_null()).then(|| unsafe { message.add(*id).cast::<u64>().read_unaligned() });
    // A message may be built within another.
    let outer = enter(id);
    let node = unsafe { original(message, a1, a2, a3, a4, a5, a6, a7) };
    leave(outer);
    node
}

/// The two counts ahead of what an `Rc` shares, such as a callback.
const COUNTS: usize = 2 * size_of::<usize>();

/// Notes which message the callback that a row gives its text is of.
unsafe extern "C" fn give_detour(out: Word, settings: Word, callback: Word, table: Word) -> Word {
    if table == ROWS.wait().table {
        CALLBACKS.with_borrow_mut(|callbacks| {
            match super::messages::building() {
                Some(message) => callbacks.insert(callback + COUNTS, message),
                None => callbacks.remove(&(callback + COUNTS)),
            };
        });
    }
    unsafe { GIVE.wait()(out, settings, callback, table) }
}

/// The message that a row's `callback` is of.
fn message(callback: usize) -> Option<u64> {
    CALLBACKS.with_borrow(|callbacks| callbacks.get(&callback).copied())
}

/// Starts on the text of `message`, and gives what to [`leave`] with.
fn enter(message: Option<u64>) -> [bool; 2] {
    let hides = |part| message.is_some_and(|message| hidden(part, message));
    [
        BARE.replace(hides(Part::Emojis)),
        FLAT.replace(hides(Part::Line)),
    ]
}

fn leave([bare, flat]: [bool; 2]) {
    BARE.set(bare);
    FLAT.set(flat);
}

/// Builds a run of text. In a chat row, the row's callback tells of which message.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn renderer_detour(
    out: Word,
    a1: Word,
    a2: Word,
    settings: *const u8,
    font: *const Font,
    a5: Word,
    size: f32,
    last: Word,
) -> Word {
    let rows = ROWS.wait();
    // SAFETY: the settings are borrowed for the call, and so is the font.
    let ([callback, table], mut own) = unsafe {
        let callback = settings.add(rows.callback).cast::<[usize; 2]>();
        (callback.read_unaligned(), font.read_unaligned())
    };
    let outer = (callback != 0 && table == rows.table).then(|| enter(message(callback + COUNTS)));
    let font = if FLAT.get() {
        guard::acting(guard::Part::Emojis);
        own.size = NO_SIZE;
        own.line = NO_SIZE;
        &raw const own
    } else {
        font
    };
    let out = unsafe { RENDERER.wait()(out, a1, a2, settings, font, a5, size, last) };
    if let Some(outer) = outer {
        leave(outer);
    }
    out
}

/// Draws an emoji of a chat row.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn draw_detour(
    out: Word,
    callback: Word,
    a2: Word,
    a3: Word,
    a4: Word,
    a5: Word,
    size: f32,
    last: Word,
) -> Word {
    let bare = message(callback).is_some_and(|message| hidden(Part::Emojis, message));
    if bare {
        guard::acting(guard::Part::Emojis);
    }
    let size = if bare { NO_SIZE } else { size };
    unsafe { DRAW.wait()(out, callback, a2, a3, a4, a5, size, last) }
}

unsafe extern "C" fn emoji_detour<const KIND: usize>(
    out: Word,
    a1: Word,
    a2: Word,
    size: f32,
) -> Word {
    let bare = BARE.get();
    static SHOWN: [AtomicBool; 2] = [const { AtomicBool::new(false) }; 2];
    // Once each, so the terminal tells that a build still draws them through here.
    if !SHOWN[usize::from(bare)].swap(true, Ordering::Relaxed) {
        eprintln!(
            "[waveycord] Emojis {}.",
            if bare { "hidden" } else { "drawn" }
        );
    }
    if bare {
        guard::acting(guard::Part::Emojis);
    }
    let size = if bare { NO_SIZE } else { size };
    unsafe { IMAGES[KIND].wait()(out, a1, a2, size) }
}
