//! Shows what a message said before above what it says now, as Discord itself draws a
//! message's text: with its formatting, and "(edited)" after it.
//!
//! Discord only has the text as it is, so a copy is kept of each one that is drawn.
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
    collections::{HashMap, VecDeque},
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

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

/// How many messages' texts are kept, the latest drawn ones, and how many of each.
const MOST: usize = 2000;
const MOST_OF_ONE: usize = 21;

static DRAW: OnceLock<DrawFn> = OnceLock::new();
/// Whether there being nothing before a text is told by a [`Placed`].
static PLACED: OnceLock<bool> = OnceLock::new();
static CHILD: OnceLock<ChildFn> = OnceLock::new();
static LABEL: OnceLock<LabelFn> = OnceLock::new();
static OPACITY: OnceLock<OpacityFn> = OnceLock::new();
static CLONE: OnceLock<CloneFn> = OnceLock::new();
static DROP: OnceLock<DropFn> = OnceLock::new();
static FREE: OnceLock<FreeFn> = OnceLock::new();
static BUTTONS: OnceLock<ButtonsFn> = OnceLock::new();
static ABOVE: RwLock<Vec<Above>> = RwLock::new(Vec::new());
static BARE: RwLock<Vec<Bare>> = RwLock::new(Vec::new());

thread_local! {
    static KEPT: RefCell<Texted> = RefCell::default();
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

/// The texts of messages, by what they say.
struct Texted<T = Owned> {
    of: HashMap<u64, Vec<(String, T)>>,
    order: VecDeque<u64>,
}

impl<T> Default for Texted<T> {
    fn default() -> Self {
        Self {
            of: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

impl<T> Texted<T> {
    fn keep(&mut self, message: u64, content: &str, copy: impl FnOnce() -> T) {
        let texts = self.of.entry(message).or_default();
        if texts.is_empty() {
            self.order.push_back(message);
        }
        if texts.iter().any(|(known, _)| known == content) {
            return;
        }
        if texts.len() >= MOST_OF_ONE {
            texts.remove(0);
        }
        texts.push((content.to_owned(), copy()));
        if self.order.len() > MOST
            && let Some(oldest) = self.order.pop_front()
        {
            self.of.remove(&oldest);
        }
    }

    fn get(&self, message: u64, content: &str) -> Option<&T> {
        let mut texts = self.of.get(&message)?.iter();
        texts
            .find(|(known, _)| known == content)
            .map(|(_, text)| text)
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

pub(super) static PATCH: Patch<Texts> = Patch {
    name: "Earlier texts of messages",
    plugins: &["MessageLogger"],
    find: |discord| texts::find(discord.index),
    replacement: &[
        keep(|found| found.label, &LABEL),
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
    let above = ABOVE.read().unwrap_or_else(PoisonError::into_inner).clone();
    let texts = above.iter().flat_map(|above| above(id)).collect::<Vec<_>>();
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
    let buttons = unsafe { BUTTONS.wait()(kind, parts) };
    let bare = messages::drawing().is_some_and(|message| {
        let bare = BARE.read().unwrap_or_else(PoisonError::into_inner).clone();
        std::panic::catch_unwind(|| bare.iter().any(|bare| bare(message.id))).unwrap_or(false)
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
    fn a_text_is_copied_once_and_found_by_what_it_says() {
        let mut kept = Texted::<usize>::default();
        kept.keep(1, "a", || 1);
        kept.keep(1, "a", || unreachable!());
        kept.keep(1, "b", || 2);
        assert_eq!(kept.get(1, "a"), Some(&1));
        assert_eq!(kept.get(1, "b"), Some(&2));
        assert_eq!((kept.get(1, "c"), kept.get(2, "a")), (None, None));
    }

    #[test]
    fn the_oldest_texts_are_let_go_of() {
        let mut kept = Texted::<usize>::default();
        for id in 0..=MOST as u64 {
            kept.keep(id, "a", || 0);
        }
        assert_eq!((kept.of.len(), kept.order.len()), (MOST, MOST));
        assert!(kept.get(0, "a").is_none());
        for number in 0..=MOST_OF_ONE {
            kept.keep(9, &number.to_string(), || number);
        }
        assert_eq!(kept.of[&9].len(), MOST_OF_ONE);
        assert!(kept.get(9, &MOST_OF_ONE.to_string()).is_some());
    }

    #[test]
    fn a_text_is_as_large_as_discords() {
        assert_eq!(size_of::<Text>(), TEXT);
    }
}
