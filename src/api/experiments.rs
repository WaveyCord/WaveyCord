//! Puts a warning at the top of Discord's page of experiments.
use super::views::{self, Node, Typography};
use crate::{engine::hook, guard};
use std::sync::OnceLock;

/// A card that warns: red, with a title and paragraphs.
pub struct Warning {
    pub title: &'static str,
    pub paragraphs: &'static [&'static str],
}

/// The last eight are on the stack, of which some versions of Discord take but five.
type PageFn = unsafe extern "C" fn(
    usize,
    usize,
    Node,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
) -> Node;

static PAGE: OnceLock<PageFn> = OnceLock::new();
static WARNING: OnceLock<&'static Warning> = OnceLock::new();

/// Shows `warning` above the experiments. The first one stays.
pub fn warn(warning: &'static Warning) {
    let _ = WARNING.set(warning);
}

pub(super) fn install(page: usize) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // located function does and forwards it.
    unsafe {
        let original = hook::entry(page, page_detour as *const () as usize)?;
        let _ = PAGE.set(std::mem::transmute::<usize, PageFn>(original));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn page_detour(
    name: usize,
    length: usize,
    content: Node,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
    g: usize,
    h: usize,
    i: usize,
    j: usize,
    k: usize,
) -> Node {
    let above = std::panic::catch_unwind(|| {
        let warning = WARNING.get()?;
        if !guard::allowed(guard::Part::Experiments) {
            return None;
        }
        guard::acting(guard::Part::Experiments);
        // SAFETY: on the render thread, while Discord draws the page.
        unsafe { card(warning) }
    });
    let content = match above.ok().flatten() {
        // SAFETY: both are live nodes, which the new one takes over.
        Some((page, card)) => unsafe { views::child(views::child(page, card), content) },
        None => content,
    };
    unsafe { PAGE.wait()(name, length, content, a, b, c, d, e, f, g, h, i, j, k) }
}

/// An empty node for the page, and the card.
unsafe fn card(warning: &Warning) -> Option<(Node, Node)> {
    /// `#e7828430` and `#e78284`.
    const BACKGROUND: u32 = 0xE782_8430;
    const BORDER: u32 = 0xE782_84FF;
    // SAFETY: as for this function. Every node goes into the next.
    unsafe {
        let page = views::empty()?;
        let mut card = views::refined(views::empty()?, |pen| {
            pen.padding(2.0);
            pen.outline(true);
            // 5 pixels.
            pen.rounded(0.3125);
            pen.background(BACKGROUND);
            pen.border_color(BORDER);
        })?;
        card = views::child(card, views::words(warning.title, Typography::Title)?);
        for paragraph in warning.paragraphs {
            let words = views::words(paragraph, Typography::Body)?;
            let words = views::refined(words, |pen| pen.padding_top(0.5))?;
            card = views::child(card, words);
        }
        let below = views::refined(views::empty()?, |pen| pen.padding_bottom(1.0))?;
        Some((page, views::child(below, card)))
    }
}
