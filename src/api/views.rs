//! Patches how GPUI views draw.
//!
//! Discord boxes a part of a message, like its attachments, as a `dyn View`. A
//! view's method table has two entries that draw it, as one node or as a list,
//! which every copy of the view goes through whoever made it and however long it
//! was kept. A patch replaces both entries of one kind of view.
use super::theme;
use crate::engine::{
    find::{
        content,
        node::{self, DRAW, Nodes},
    },
    hook, patch,
};
use crate::{
    guard,
    style::Pen,
    ui::{self, SharedString},
};
use std::{
    ffi::c_void,
    sync::{
        OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) type Node = *mut c_void;
/// `draw(&view, &context) -> node`.
type OneFn = unsafe extern "C" fn(*const u8, *const c_void) -> Node;
/// `draw_all(out, &view, &context) -> out`.
type ManyFn = unsafe extern "C" fn(*mut [usize; 3], *const u8, *const c_void) -> *mut [usize; 3];
type StyleFn = unsafe extern "C" fn(*const Node) -> *mut u8;
type ChildFn = unsafe extern "C" fn(Node, Node) -> Node;
type SaturateFn = unsafe extern "C" fn(Node, f32) -> Node;
type EmptyFn = unsafe extern "C" fn() -> Node;
/// `list(out, node) -> out`, a `Vec` holding `node`.
type ListFn = unsafe extern "C" fn(*mut [usize; 3], Node) -> *mut [usize; 3];

const KINDS: usize = 3;

/// A kind of view that can be patched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum View {
    /// A message's images, videos and files.
    Attachments,
    /// A message's embeds and link previews.
    Embeds,
    Stickers,
}

/// What becomes of a view about to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// As Discord draws it.
    Keep,
    /// Not at all.
    Nothing,
    /// Built but not laid out, so that its images stay loaded for when it shows.
    Unseen,
    /// As Discord draws it, but without any color.
    Gray,
    /// As a line of Discord's small muted text, in italics.
    Text(&'static str),
}

/// Decides for the view of the message with this id.
pub type Patch = fn(message: u64) -> Draw;

/// Discord's functions for text in a node, and where a style keeps whether text
/// leans.
struct Text {
    typography: usize,
    color: usize,
    push: usize,
    style: usize,
    leans: usize,
}

struct Original {
    one: OneFn,
    many: ManyFn,
    message: usize,
}

static ORIGINALS: [OnceLock<Original>; KINDS] = [const { OnceLock::new() }; KINDS];
static EMPTY: OnceLock<EmptyFn> = OnceLock::new();
/// What gives a node's style, and where that keeps how the node is laid out.
static LAYOUT: OnceLock<(StyleFn, usize)> = OnceLock::new();
static LIST: OnceLock<ListFn> = OnceLock::new();
static TEXT: OnceLock<Text> = OnceLock::new();
static CHILD: OnceLock<ChildFn> = OnceLock::new();
static SATURATE: OnceLock<SaturateFn> = OnceLock::new();
static PATCHES: RwLock<Vec<(View, Patch)>> = RwLock::new(Vec::new());

/// Has `patch` decide each time a `view` draws. The first to change it wins.
pub fn patch(view: View, patch: Patch) {
    PATCHES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push((view, patch));
}

/// Points the method tables at our entries, before Discord's threads start.
pub(crate) static PATCH: patch::Patch<Nodes> = patch::Patch {
    name: "Images and embeds",
    shared: true,
    required: true,
    find: |discord| discord.nodes().cloned(),
    ready: |found| {
        let _ = EMPTY.set(unsafe { std::mem::transmute::<usize, EmptyFn>(found.empty) });
        let _ = CHILD.set(unsafe { std::mem::transmute::<usize, ChildFn>(found.child) });
        let _ = LIST.set(unsafe { std::mem::transmute::<usize, ListFn>(found.list) });
        if let Some(display) = ui::display_offset() {
            let style = unsafe { std::mem::transmute::<usize, StyleFn>(found.style) };
            let _ = LAYOUT.set((style, display));
        }
        if let Some((_, leans)) = ui::text_offsets() {
            let _ = TEXT.set(Text {
                typography: found.typography,
                color: found.color,
                push: found.text,
                style: found.style,
                leans,
            });
        }
        let [attachments, embeds] = found.views;
        take_over(
            attachments,
            one_detour::<0>,
            many_detour::<0>,
            &ORIGINALS[0],
        );
        take_over(embeds, one_detour::<1>, many_detour::<1>, &ORIGINALS[1]);
        Ok(())
    },
    ..patch::Patch::BASE
};

/// After [`install`].
pub(crate) static STICKERS: patch::Patch<node::View> = patch::Patch {
    name: "Hiding stickers",
    find: |discord| content::stickers(discord.index),
    ready: |view| {
        LAYOUT.get().ok_or("nodes cannot be hidden")?;
        take_over(view, one_detour::<2>, many_detour::<2>, &ORIGINALS[2]);
        Ok(())
    },
    ..patch::Patch::BASE
};

/// After [`install`].
pub(crate) static GRAY: patch::Patch<usize> = patch::Patch {
    name: "Gray images",
    find: |discord| node::saturate(discord.index),
    ready: |found| {
        let _ = SATURATE.set(unsafe { std::mem::transmute::<usize, SaturateFn>(found) });
        Ok(())
    },
    ..patch::Patch::BASE
};

/// `node` without any color, if that can be done.
unsafe fn gray(node: Node) -> Node {
    match SATURATE.get() {
        // SAFETY: it takes the live node over and gives it back.
        Some(saturate) => unsafe { saturate(node, 0.0) },
        None => node,
    }
}

fn take_over(view: node::View, one: OneFn, many: ManyFn, slot: &OnceLock<Original>) {
    let entry = |at: usize| (view.methods + at) as *mut usize;
    // SAFETY: the locator found code at both entries of the mapped table.
    unsafe {
        let _ = slot.set(Original {
            one: std::mem::transmute::<usize, OneFn>(entry(DRAW[0]).read()),
            many: std::mem::transmute::<usize, ManyFn>(entry(DRAW[1]).read()),
            message: view.message,
        });
        let writes = [
            (entry(DRAW[0]).addr(), one as usize),
            (entry(DRAW[1]).addr(), many as usize),
        ];
        if let Err(error) = hook::words(&writes) {
            eprintln!("[waveycord] A view's method table cannot be written ({error}).");
        }
    }
}

/// The node that `original` draws `view` as, left out of the layout.
unsafe fn unseen(original: &Original, view: *const u8, context: *const c_void) -> Node {
    /// `Display::None`, after block, flex and grid.
    const NONE: u8 = 3;
    // SAFETY: on the render thread, with a live node that is ours until returned.
    unsafe {
        let node = (original.one)(view, context);
        if let Some((style, display)) = LAYOUT.get() {
            let style = style(&raw const node);
            if !style.is_null() {
                style.add(*display).write(NONE);
            }
        }
        node
    }
}

/// What patches make of `view`, a live view of kind `KIND`.
unsafe fn decide<const KIND: usize>(view: *const u8, original: &Original) -> Draw {
    const NAMES: [View; KINDS] = [View::Attachments, View::Embeds, View::Stickers];
    static DRAWN: [AtomicBool; KINDS] = [const { AtomicBool::new(false) }; KINDS];
    static CHANGED: [AtomicBool; KINDS] = [const { AtomicBool::new(false) }; KINDS];
    let part = if NAMES[KIND] == View::Stickers {
        guard::Part::Stickers
    } else {
        guard::Part::Media
    };
    let message = unsafe { view.add(original.message).cast::<u64>().read() };
    let draw = std::panic::catch_unwind(|| {
        PATCHES
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(view, _)| *view == NAMES[KIND])
            .map(|(_, patch)| patch(message))
            .find(|draw| *draw != Draw::Keep)
    });
    let draw = draw
        .ok()
        .flatten()
        .filter(|_| guard::allowed(part))
        .unwrap_or(Draw::Keep);
    if draw != Draw::Keep {
        guard::acting(part);
    }
    // Once each, so the terminal tells that a build still draws through here.
    let (first, what) = if draw == Draw::Keep {
        (&DRAWN[KIND], "drawn")
    } else {
        (&CHANGED[KIND], "changed by a plugin")
    };
    if !first.swap(true, Ordering::Relaxed) {
        eprintln!("[waveycord] {:?} view {what}.", NAMES[KIND]);
    }
    draw
}

/// A node with nothing in it, once those can be made.
pub(super) fn empty() -> Option<Node> {
    // SAFETY: Discord's own, which takes nothing.
    EMPTY.get().map(|empty| unsafe { empty() })
}

/// `parent` with `child` as its last.
///
/// # Safety
/// Both are live nodes, which this takes over, after [`empty`] gave one.
pub(super) unsafe fn child(parent: Node, child: Node) -> Node {
    unsafe { CHILD.wait()(parent, child) }
}

/// `node` with what `write` does to its style.
///
/// # Safety
/// It is a live node, which this takes over.
pub(super) unsafe fn refined(node: Node, write: impl FnOnce(&Pen)) -> Option<Node> {
    let (style, _) = LAYOUT.get()?;
    let at = ui::elements()?.style.as_ref()?;
    write(&unsafe { at.refine(style(&raw const node)) }?);
    Some(node)
}

/// How words look.
#[derive(Clone, Copy)]
pub(super) enum Typography {
    /// As a heading.
    Title,
    /// 14 pixels large.
    Body,
}

/// A node with `line` in the color of most text.
///
/// # Safety
/// On the render thread, while Discord draws something.
pub(super) unsafe fn words(line: &'static str, typography: Typography) -> Option<Node> {
    const BODY: u32 = 0xF;
    let number = match typography {
        Typography::Title => ui::elements()?.title,
        Typography::Body => BODY,
    };
    // SAFETY: as for this function.
    unsafe { typeset(&SharedString::new(line), number, "text-default") }
}

/// `line` has to own nothing.
unsafe fn typeset(line: &SharedString, typography: u32, color: &str) -> Option<Node> {
    const WHITE: u32 = 0xFFFF_FFFF;
    type With<T> = unsafe extern "C" fn(Node, T) -> Node;
    let text = TEXT.get()?;
    // SAFETY: each builder takes the live node over and gives a live one, and the string
    // is copied.
    unsafe {
        let color = theme::color(color).unwrap_or(WHITE);
        let node = std::mem::transmute::<usize, With<u32>>(text.typography)(empty()?, typography);
        let node = std::mem::transmute::<usize, With<u32>>(text.color)(node, color);
        let push = std::mem::transmute::<usize, With<*const SharedString>>(text.push);
        Some(push(node, line))
    }
}

/// A node with `line` in Discord's own small muted text.
unsafe fn text_node(line: &'static str) -> Node {
    /// Discord's text style for descriptions.
    const SMALL: u32 = 0xF;
    /// `--text-muted`, as `0xRRGGBBAA`.
    const MUTED: u32 = 0x949B_A4FF;
    const ITALIC: u8 = 1;
    type With<T> = unsafe extern "C" fn(Node, T) -> Node;
    // SAFETY: on the render thread. Each builder takes the live node over and
    // gives a live one, and the static string owns nothing.
    unsafe {
        let node = EMPTY.wait()();
        let Some(text) = TEXT.get() else {
            return node;
        };
        let node = std::mem::transmute::<usize, With<u32>>(text.typography)(node, SMALL);
        let node = std::mem::transmute::<usize, With<u32>>(text.color)(node, MUTED);
        let style = std::mem::transmute::<usize, unsafe extern "C" fn(*const Node) -> *mut u8>(
            text.style,
        )(&raw const node);
        if !style.is_null() {
            style.add(text.leans).write(ITALIC);
        }
        std::mem::transmute::<usize, With<*const SharedString>>(text.push)(
            node,
            &SharedString::new(line),
        )
    }
}

unsafe extern "C" fn one_detour<const KIND: usize>(
    view: *const u8,
    context: *const c_void,
) -> Node {
    let original = ORIGINALS[KIND].wait();
    unsafe {
        match decide::<KIND>(view, original) {
            Draw::Keep => (original.one)(view, context),
            Draw::Nothing => EMPTY.wait()(),
            Draw::Unseen => unseen(original, view, context),
            Draw::Gray => gray((original.one)(view, context)),
            Draw::Text(line) => text_node(line),
        }
    }
}

unsafe extern "C" fn many_detour<const KIND: usize>(
    out: *mut [usize; 3],
    view: *const u8,
    context: *const c_void,
) -> *mut [usize; 3] {
    let original = ORIGINALS[KIND].wait();
    unsafe {
        match decide::<KIND>(view, original) {
            Draw::Keep => (original.many)(out, view, context),
            // An empty `Vec` of nodes: no capacity, a dangling pointer, no length.
            Draw::Nothing => {
                out.write([0, align_of::<Node>(), 0]);
                out
            }
            Draw::Unseen => LIST.wait()(out, unseen(original, view, context)),
            Draw::Gray => {
                let out = (original.many)(out, view, context);
                let [_, nodes, length] = out.read();
                let nodes = std::ptr::with_exposed_provenance_mut::<Node>(nodes);
                for at in 0..length {
                    nodes.add(at).write(gray(nodes.add(at).read()));
                }
                out
            }
            Draw::Text(line) => LIST.wait()(out, text_node(line)),
        }
    }
}
