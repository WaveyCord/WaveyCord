//! Patches how GPUI views draw.
//!
//! Discord boxes a part of a message, like its attachments, as a `dyn View`. A
//! view's method table has two entries that draw it, as one node or as a list,
//! which every copy of the view goes through whoever made it and however long it
//! was kept. A patch replaces both entries of one kind of view.
use crate::ui::{self, SharedString};
use phoenix_sigs::{
    index::{Index, Op, Value, flow},
    locate::header,
};
use std::{
    ffi::c_void,
    sync::{
        OnceLock, PoisonError, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

type Node = *mut c_void;
/// `draw(&view, &context) -> node`.
type OneFn = unsafe extern "C" fn(*const u8, *const c_void) -> Node;
/// `draw_all(out, &view, &context) -> out`.
type ManyFn = unsafe extern "C" fn(*mut [usize; 3], *const u8, *const c_void) -> *mut [usize; 3];
type EmptyFn = unsafe extern "C" fn() -> Node;
/// `list(out, node) -> out`, a `Vec` holding `node`.
type ListFn = unsafe extern "C" fn(*mut [usize; 3], Node) -> *mut [usize; 3];

/// Where a view's method table draws it as one node, then as a list.
const DRAW: [usize; 2] = [0x48, 0x50];
const KINDS: usize = 2;

/// A kind of view that can be patched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum View {
    /// A message's images, videos and files.
    Attachments,
    /// A message's embeds and link previews.
    Embeds,
}

/// What becomes of a view about to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Draw {
    /// As Discord draws it.
    Keep,
    /// Not at all.
    Nothing,
    /// As a line of Discord's small muted text, in italics.
    Text(&'static str),
}

/// Decides for the view of the message with this id.
pub type Patch = fn(message: u64) -> Draw;

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    vtable: usize,
    /// Where the view keeps its message's id.
    message: usize,
}

#[derive(Debug)]
pub struct Found {
    views: [Layout; KINDS],
    /// Makes a node that shows nothing.
    empty: usize,
    /// Makes the list of nodes a view draws from one.
    list: usize,
    text: Option<Text>,
}

/// Discord's functions for text in a node. Each but `style` takes a node and
/// gives the one to go on with.
#[derive(Clone, Copy, Debug)]
struct Text {
    /// `typography(node, style: u32)`.
    typography: usize,
    /// `color(node, rgba: u32)`.
    color: usize,
    /// `push(node, &string)`.
    push: usize,
    /// `style(&node) -> &mut StyleRefinement`.
    style: usize,
    /// Where a style keeps whether text leans.
    font_style: usize,
}

struct Original {
    one: OneFn,
    many: ManyFn,
    message: usize,
}

static ORIGINALS: [OnceLock<Original>; KINDS] = [const { OnceLock::new() }; KINDS];
static EMPTY: OnceLock<EmptyFn> = OnceLock::new();
static LIST: OnceLock<ListFn> = OnceLock::new();
static TEXT: OnceLock<Text> = OnceLock::new();
static PATCHES: RwLock<Vec<(View, Patch)>> = RwLock::new(Vec::new());

/// Has `patch` decide each time a `view` draws. The first to change it wins.
pub fn patch(view: View, patch: Patch) {
    PATCHES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push((view, patch));
}

pub fn locate(index: &Index<'_>) -> Result<Found, String> {
    let views = [
        layout(index, "row_attachments/hooks.rs")?,
        layout(index, "row_embeds_hooks.rs")?,
    ];
    // Both kinds start from, or fall back to, the same empty node.
    let [attachments, embeds] = views.map(|view| {
        let draw = index.image.read_usize(view.vtable + DRAW[0]);
        draw.and_then(|draw| index.func(draw).ok())
            .map(|draw| {
                draw.steps()
                    .iter()
                    .filter_map(|step| match step.op {
                        Op::Call(target) | Op::Jump(target) => Some(target),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    let shared = attachments
        .iter()
        .filter(|target| embeds.contains(target))
        .collect::<Vec<_>>();
    let &[&empty] = shared.as_slice() else {
        return Err(format!("{} functions make an empty node", shared.len()));
    };
    // The attachments' list entry ends in turning its one node into a list.
    let list = index
        .image
        .read_usize(views[0].vtable + DRAW[1])
        .and_then(|draw| index.func(draw).ok())
        .and_then(|draw| match draw.steps().last()?.op {
            Op::Jump(target) => Some(target),
            _ => None,
        })
        .ok_or("attachments make no list of nodes")?;
    Ok(Found {
        views,
        empty,
        list,
        text: text(index, empty)
            .map_err(|error| eprintln!("[waveycord] Views cannot draw text ({error})."))
            .ok(),
    })
}

fn text(index: &Index<'_>, empty: usize) -> Result<Text, String> {
    let (text_color, font_style) = ui::text_offsets().ok_or("text style missing")?;
    let header = header::message_header(index)?;
    let text = header::node_text(index, &header)?;
    if text.new != empty {
        return Err("text starts from another node".into());
    }
    Ok(Text {
        typography: header::name_style(index, &header)?.typography,
        color: text.color,
        push: text.push,
        style: header::node_style(index, &text, text_color)?,
        font_style,
    })
}

/// The view that the hook in source `file` boxes with its message's id.
fn layout(index: &Index<'_>, file: &str) -> Result<Layout, String> {
    let id = index.isa.arg(0).ok_or("no argument registers")?;
    let sp = index.isa.sp();
    index
        .source(file)
        .one(file)?
        .calls()
        .into_iter()
        .filter_map(|callee| index.func(callee).ok())
        .find_map(|boxes| {
            let steps = boxes.steps();
            let vtable = steps.iter().find_map(|step| match step.op {
                Op::Addr { target, .. }
                    if DRAW.iter().all(|&at| {
                        index
                            .image
                            .read_usize(target + at)
                            .is_some_and(|draw| index.image.is_code(draw))
                    }) =>
                {
                    Some(target)
                }
                _ => None,
            })?;
            let size = index.image.read_usize(vtable + 8)?;
            let mut message = None;
            flow::follow(index.isa, &steps, id, |step, holds| {
                if let Op::Store {
                    value: Value::Reg(value),
                    base,
                    offset,
                    size: 8,
                } = step.op
                    && base != sp
                    && holds(value)
                    && offset > 0
                    && let Ok(offset) = usize::try_from(offset)
                    && offset + 8 <= size
                {
                    message = message.or(Some(offset));
                }
            });
            Some(Layout {
                vtable,
                message: message?,
            })
        })
        .ok_or_else(|| format!("{file} boxes no view"))
}

/// Points the method tables at our entries, before Discord's threads start.
pub fn install(found: Found) {
    let _ = EMPTY.set(unsafe { std::mem::transmute::<usize, EmptyFn>(found.empty) });
    let _ = LIST.set(unsafe { std::mem::transmute::<usize, ListFn>(found.list) });
    if let Some(text) = found.text {
        let _ = TEXT.set(text);
    }
    let entries: [(OneFn, ManyFn); KINDS] = [
        (one_detour::<0>, many_detour::<0>),
        (one_detour::<1>, many_detour::<1>),
    ];
    for ((view, (one, many)), slot) in found.views.into_iter().zip(entries).zip(&ORIGINALS) {
        let entry = |at: usize| (view.vtable + at) as *mut usize;
        // SAFETY: the locator found code at both entries of the mapped table.
        unsafe {
            let _ = slot.set(Original {
                one: std::mem::transmute::<usize, OneFn>(entry(DRAW[0]).read()),
                many: std::mem::transmute::<usize, ManyFn>(entry(DRAW[1]).read()),
                message: view.message,
            });
            if writable(entry(DRAW[0]).cast(), DRAW[1] - DRAW[0] + 8) {
                entry(DRAW[0]).write(one as usize);
                entry(DRAW[1]).write(many as usize);
            } else {
                eprintln!("[waveycord] A view's method table cannot be written.");
            }
        }
    }
}

/// Lets constant data be written, which the loader has made read-only.
unsafe fn writable(at: *mut c_void, length: usize) -> bool {
    let page = usize::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or(4096);
    let start = at.addr() & !(page - 1);
    let length = at.addr() + length - start;
    unsafe {
        libc::mprotect(
            start as *mut c_void,
            length,
            libc::PROT_READ | libc::PROT_WRITE,
        ) == 0
    }
}

/// What patches make of `view`, a live view of kind `KIND`.
unsafe fn decide<const KIND: usize>(view: *const u8, original: &Original) -> Draw {
    const NAMES: [View; KINDS] = [View::Attachments, View::Embeds];
    static DRAWN: [AtomicBool; KINDS] = [const { AtomicBool::new(false) }; KINDS];
    static CHANGED: [AtomicBool; KINDS] = [const { AtomicBool::new(false) }; KINDS];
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
    let draw = draw.ok().flatten().unwrap_or(Draw::Keep);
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
            style.add(text.font_style).write(ITALIC);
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
            Draw::Text(line) => LIST.wait()(out, text_node(line)),
        }
    }
}
