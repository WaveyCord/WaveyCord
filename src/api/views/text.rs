//! Nodes with text in them.
use super::{EMPTY, Node, empty};
use crate::{
    api::theme,
    ui::{self, SharedString},
};
use std::sync::OnceLock;

pub(super) static TEXT: OnceLock<Text> = OnceLock::new();

/// Discord's functions for text in a node, and where a style keeps whether text
/// leans.
pub(super) struct Text {
    pub(super) typography: usize,
    pub(super) color: usize,
    pub(super) push: usize,
    pub(super) style: usize,
    pub(super) leans: usize,
}

/// How words look.
#[derive(Clone, Copy)]
pub(in crate::api) enum Typography {
    /// As a heading.
    Title,
    /// 14 pixels large.
    Body,
}

/// A node with `line` in the color of most text.
///
/// # Safety
/// On the render thread, while Discord draws something.
pub(in crate::api) unsafe fn words(line: &'static str, typography: Typography) -> Option<Node> {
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
pub(super) unsafe fn text_node(line: &'static str) -> Node {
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
