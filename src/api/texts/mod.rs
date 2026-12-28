//! Shows what a message said before above what it says now, as Discord itself draws a
//! message's text: with its formatting, and "(edited)" after it.
//!
//! Discord only has the text as it is, so a copy is kept of each one that is drawn.
mod edited;
mod kept;

use super::{messages, views};
use crate::{
    engine::{
        find::texts::{self, Placed, TEXT, Texts},
        patch::{Patch, call, function, keep},
    },
    guard,
};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

pub use edited::on_edited;
pub(super) use edited::{EDITED, pressed};
use edited::{LABEL, label_detour};
use kept::Texted;

type Node = *mut c_void;

/// A text of before.
pub struct Before {
    pub content: String,
    /// What its "(edited)" says when hovered.
    pub about: String,
}

/// Gives the texts to show above that of the message with this id, the oldest first.
pub type Above = fn(message: u64) -> Vec<Before>;
/// Whether the message with this id goes without its buttons when hovered.
pub type Bare = fn(message: u64) -> bool;

/// A `Vec` of blocks, then two flags.
#[repr(C)]
struct Text {
    blocks: [usize; 3],
    flags: [u8; TEXT - 3 * size_of::<usize>()],
}

/// A `String`. Without room of its own, it is not freed.
#[repr(C)]
struct Borrowed {
    room: usize,
    start: *const u8,
    length: usize,
}

/// What text is set in: its color, as hue, saturation, lightness and alpha, then sizes.
type Font = [f32; 4];
type DrawFn = unsafe extern "C" fn(
    *const Text,
    u64,
    *const c_void,
    *const Font,
    Node,
    Node,
    f32,
    u32,
) -> Node;
type ChildFn = unsafe extern "C" fn(Node, Node) -> Node;
type LabelFn = unsafe extern "C" fn(*const Borrowed, *const Borrowed, *const c_void) -> Node;
type OpacityFn = unsafe extern "C" fn(Node, f32) -> Node;
type CloneFn = unsafe extern "C" fn(*mut [usize; 3], *const [usize; 3]) -> *mut [usize; 3];
type DropFn = unsafe extern "C" fn(*mut [usize; 3]);
type ButtonsFn = unsafe extern "C" fn(u8, *const c_void) -> Node;
type FreeFn = unsafe extern "C" fn(*const Node);

static DRAW: OnceLock<DrawFn> = OnceLock::new();
/// Whether there being nothing before a text is told by a [`Placed`].
static PLACED: OnceLock<bool> = OnceLock::new();
static CHILD: OnceLock<ChildFn> = OnceLock::new();
static OPACITY: OnceLock<OpacityFn> = OnceLock::new();
static CLONE: OnceLock<CloneFn> = OnceLock::new();
static DROP: OnceLock<DropFn> = OnceLock::new();
static FREE: OnceLock<FreeFn> = OnceLock::new();
static BUTTONS: OnceLock<ButtonsFn> = OnceLock::new();
static ABOVE: RwLock<Vec<Above>> = RwLock::new(Vec::new());
static BARE: RwLock<Vec<Bare>> = RwLock::new(Vec::new());

thread_local! {
    static KEPT: RefCell<Texted<Owned>> = RefCell::default();
    /// What goes above the text that is being drawn.
    static WAITING: Cell<Vec<Node>> = const { Cell::new(Vec::new()) };
}

/// A copy of one of Discord's texts.
struct Owned(Text);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: Discord's own, for what its own clone made, once.
        unsafe { DROP.wait()(&raw mut self.0.blocks) };
    }
}

pub fn ready() -> bool {
    DRAW.get().is_some()
}

pub fn above(above: Above) {
    ABOVE
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(above);
}

pub fn without_buttons(bare: Bare) {
    BARE.write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(bare);
}

pub(crate) static PATCH: Patch<Texts> = Patch {
    name: "Earlier texts of messages",
    find: |discord| texts::find(discord.index, discord.messages()?),
    replacement: &[
        function(|found| found.label, &LABEL, label_detour),
        keep(|found| found.opacity, &OPACITY),
        keep(|found| found.clone, &CLONE),
        keep(|found| found.drop, &DROP),
        keep(|found| found.free, &FREE),
        call(|found| found.draw, &DRAW, draw_detour),
        call(|found| found.child, &CHILD, child_detour),
        function(|found| found.buttons, &BUTTONS, buttons_detour),
    ],
    ready: |found| {
        let _ = PLACED.set(found.placed);
        edited::ready(found.clicks);
        Ok(())
    },
    ..Patch::BASE
};

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn draw_detour(
    text: *const Text,
    id: u64,
    settings: *const c_void,
    font: *const Font,
    after: Node,
    before: Node,
    size: f32,
    last: u32,
) -> Node {
    if guard::allowed(guard::Part::Edits) {
        let nodes = std::panic::catch_unwind(|| unsafe {
            drawn_before(text, id, settings, font, size, last)
        });
        WAITING.set(nodes.unwrap_or_default());
    }
    unsafe { DRAW.wait()(text, id, settings, font, after, before, size, last) }
}

/// Keeps `text`, which is about to be drawn, and draws those that go above it.
///
/// # Safety
/// The arguments are Discord's own for drawing `text`.
unsafe fn drawn_before(
    text: *const Text,
    id: u64,
    settings: *const c_void,
    font: *const Font,
    size: f32,
    last: u32,
) -> Vec<Node> {
    /// How bright they are in dark themes, and in light ones.
    const DARK: f32 = 0.8;
    const LIGHT: f32 = 0.5;
    /// Sets the ids of what is drawn for one message apart. No id of Discord's gets here.
    const APART: u32 = 58;
    let Some(message) = messages::drawing().filter(|message| message.id == id) else {
        return Vec::new();
    };
    let content = message.json["content"].as_str().unwrap_or_default();
    KEPT.with_borrow_mut(|kept| {
        kept.keep(id, content, || {
            let mut blocks = [0; 3];
            unsafe {
                CLONE.wait()(&mut blocks, &raw const (*text).blocks);
                Owned(Text {
                    blocks,
                    flags: (*text).flags,
                })
            }
        });
    });
    let texts: Vec<_> = {
        let above = ABOVE.read().unwrap_or_else(PoisonError::into_inner);
        if above.is_empty() {
            return Vec::new();
        }
        above.iter().flat_map(|above| above(id)).collect()
    };
    if texts.is_empty() {
        return Vec::new();
    }
    guard::acting(guard::Part::Edits);
    // Text is light where the theme is dark.
    let [_, _, lightness, _] = unsafe { font.read_unaligned() };
    let opacity = if lightness > 0.5 { DARK } else { LIGHT };
    KEPT.with_borrow(|kept| {
        let nodes = texts.iter().zip(1_u64..).filter_map(|(before, number)| {
            let Owned(text) = kept.get(id, &before.content)?;
            let about = || Borrowed {
                room: 0,
                start: before.about.as_ptr(),
                length: before.about.len(),
            };
            // SAFETY: the drawing of `text` with another one, which is only read. The
            // label takes over texts that own nothing, and the drawing takes the label.
            unsafe {
                let label = LABEL.wait()(&about(), &about(), settings);
                let apart = id ^ (number << APART);
                let nothing = if *PLACED.wait() {
                    std::ptr::from_ref(Placed::NOTHING).cast_mut().cast()
                } else {
                    std::ptr::null_mut()
                };
                let node = DRAW.wait()(text, apart, settings, font, label, nothing, size, last);
                Some(OPACITY.wait()(node, opacity))
            }
        });
        nodes.collect()
    })
}

/// Adds the row's text, after those that go above it.
unsafe extern "C" fn child_detour(parent: Node, text: Node) -> Node {
    let child = CHILD.wait();
    let above = WAITING.take().into_iter();
    // SAFETY: each takes over the live parent and node, and gives the parent.
    unsafe {
        let parent = above.fold(parent, |parent, node| child(parent, node));
        child(parent, text)
    }
}

unsafe extern "C" fn buttons_detour(kind: u8, parts: *const c_void) -> Node {
    messages::with_buttons();
    let buttons = unsafe { BUTTONS.wait()(kind, parts) };
    let bare = messages::drawing().is_some_and(|message| {
        std::panic::catch_unwind(|| {
            BARE.read()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .any(|bare| bare(message.id))
        })
        .unwrap_or(false)
    });
    let Some(nothing) = bare.then(views::empty).flatten() else {
        return buttons;
    };
    // SAFETY: a live node, which nothing else has.
    unsafe { FREE.wait()(&raw const buttons) };
    nothing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_as_large_as_discords() {
        assert_eq!(size_of::<Text>(), TEXT);
    }
}
