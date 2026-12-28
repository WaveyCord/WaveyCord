//! The builders of GPUI and Mana elements, found by how Discord's own forms are put
//! together. Which page of Discord's still uses them changes; these do.
mod boxes;
mod buttons;
mod colors;
mod presses;
mod texts;
mod types;

use crate::engine::{
    find::{inline, style},
    index::Index,
};
use boxes::{child, columns, push, written};
use buttons::controls;
pub(super) use buttons::handler;
use colors::paint;
use presses::listen;
use texts::{follows, muted, styled};
pub use types::{ANY_ELEMENT, COLORS, Controls, DIV, Listen, Looks, Paint, SCRATCH, Ui};

/// The builders of whole rows and columns.
const FORMS: &str = "discord-desktop-kit/src/forms.rs";
/// Other files that build plain columns with `div().flex().flex_col()`.
const COLUMNS: [&str; 3] = [
    "discord-desktop-chat/src/chat/list.rs",
    "discord-desktop-inbox/src/nav/inbox.rs",
    "discord-desktop-friends/src/nav/friends.rs",
];
/// The builders of single texts.
const TEXTS: &str = "discord-desktop-app-api/src/nav/forms.rs";

/// Discord's numbers for the style of a title, and of a description.
const TITLE: u32 = 0x13;
const DESCRIPTION: u32 = 0xF;

pub fn find(index: &Index) -> Result<Ui, String> {
    let forms = index.naming(FORMS);
    let columns = columns(index, &forms).or_else(|error| {
        COLUMNS
            .iter()
            .find_map(|file| columns(index, &index.naming(file)).ok())
            .ok_or(error)
    })?;
    let [div_new, div_flex, div_flex_col] = columns.builders;
    let div_into_any = columns.into_any;
    let div_child_div = child(index, div_into_any)?;
    for builder in [div_new, div_child_div] {
        let extent = written(index, builder, 0, 2);
        if extent == 0 || extent > DIV {
            return Err(format!("the {extent:#x} bytes of {builder:#x} do not fit"));
        }
    }
    let (push, children) = push(index, div_child_div)?;
    let text_styled = styled(index, &forms)?;
    let text_muted = muted(index, &index.naming(TEXTS), text_styled, DESCRIPTION)?;
    let child_text = follows(index, text_styled).ok_or("nothing is done with a text")?;
    let kept = |what: &str, error: String| eprintln!("[waveycord] {what} unavailable: {error}");
    let style = style::find(index, div_flex, div_flex_col)
        .map_err(|error| kept("Styling", error))
        .ok();
    let listen = style.as_ref().and_then(|style| {
        listen(index, style.path)
            .map_err(|error| kept("Page clicks", error))
            .ok()
    });
    Ok(Ui {
        caller: columns.caller,
        div_new,
        div_flex,
        div_flex_col,
        div_child_div,
        div_into_any,
        push,
        children,
        text_styled,
        title: TITLE,
        text_muted,
        child_text,
        paint: style.as_ref().and_then(|style| {
            paint(index, div_child_div, style)
                .map_err(|error| kept("Cards", error))
                .ok()
        }),
        style,
        listen,
        controls: controls(index, children)
            .map_err(|error| kept("Buttons and switches", error))
            .ok(),
        inline: inline::find(index, text_styled, text_muted, TITLE)
            .map_err(|error| kept("Icons and links in text", error))
            .ok(),
    })
}
