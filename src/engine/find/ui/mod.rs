//! The builders of GPUI and Mana elements, found around the "upload logs" row of
//! Discord's settings, which uses most of them in plain sight.
mod boxes;
mod buttons;
mod colors;
mod presses;
mod types;

use crate::engine::{
    find::{inline, style},
    index::Index,
    one,
    trace::{Value, trace},
};
use boxes::{called, columns, into_any, push, written};
use buttons::controls;
pub(super) use buttons::handler;
use colors::paint;
use presses::listen;
pub use types::{ANY_ELEMENT, COLORS, Controls, DIV, Listen, Looks, Paint, SCRATCH, Ui};

pub fn find(index: &Index) -> Result<Ui, String> {
    const LABEL: &[u8] = b"phoenix-upload-logs";
    let logs = one(index.users(LABEL), "the upload logs row")?;
    let label = index
        .text(LABEL)
        .into_iter()
        .flat_map(|at| index.references(at))
        .find(|&site| index.function(site).is_some_and(|own| own.start == logs))
        .ok_or("the upload logs row loads no label")?;
    let calls = index.calls(logs);
    let (columns, caller) = columns(index, logs, &calls)?;
    let [div_new, div_flex, div_flex_col] = columns;

    // The row is built after its button, and starts with a column of its own.
    let after = calls.iter().filter(|(site, _)| *site > label);
    let rows = after
        .clone()
        .map(|&(_, callee)| callee)
        .filter(|&callee| {
            let calls = index.calls(callee);
            calls.first().is_some_and(|call| call.1 == div_new)
                && calls.iter().take(4).any(|call| call.1 == div_flex)
        })
        .collect();
    let action_row = one(rows, "the settings row's builder")?;
    let row = called(index, action_row);
    // It puts the text block in the first column before it starts a second.
    let second = row
        .iter()
        .skip(1)
        .position(|&call| call == div_new)
        .map(|at| at + 1)
        .filter(|&at| at >= 4)
        .ok_or("the settings row has no second column")?;
    let (div_child_div, text_block) = (row[second - 1], row[second - 4]);
    if !row[second..].contains(&div_child_div) {
        return Err("the settings row puts its columns together differently".into());
    }
    for builder in [div_new, div_child_div, text_block] {
        let extent = written(index, builder, 0, 2);
        if extent == 0 || extent > DIV {
            return Err(format!("the {extent:#x} bytes of {builder:#x} do not fit"));
        }
    }
    let (push, children) = push(index, div_child_div)?;
    // The block adds a title, then a muted description: what it calls twice
    // first adds text, and what precedes that builds the text to add.
    let block = called(index, text_block);
    let (text_title, text_muted, child_text) = block
        .iter()
        .enumerate()
        .find_map(|(at, call)| {
            let again = at + 1 + block[at + 1..].iter().position(|other| other == call)?;
            Some((block[at.checked_sub(1)?], block[again - 1], *call))
        })
        .ok_or("the text block adds no two texts")?;
    let kept = |what: &str, error: String| eprintln!("[waveycord] {what} unavailable: {error}");
    let mut title = None;
    trace(&index.code(text_block), |one, held| {
        if index.callee(one) == Some(text_title)
            && let Some(Value::Number(style)) = held.argument(1)
            && matches!(held.argument(2), Some(Value::Stack(_)))
            && let Some(Value::Address(caller)) = held.argument(3)
            && index.location(caller).is_some()
        {
            title = u32::try_from(style).ok();
        }
    });
    let title = title.ok_or("a title's text is made in another way")?;
    let style = style::find(index, div_flex, div_flex_col)
        .map_err(|error| kept("Styling", error))
        .ok();
    let listen = style.as_ref().and_then(|style| {
        listen(index, style.path)
            .map_err(|error| kept("Page clicks", error))
            .ok()
    });
    let setters = after
        .map(|&(_, callee)| callee)
        .take_while(|&callee| callee != action_row)
        .collect::<Vec<_>>();
    Ok(Ui {
        caller,
        div_new,
        div_flex,
        div_flex_col,
        div_child_div,
        div_into_any: into_any(index, action_row)?,
        push,
        children,
        text_block,
        text_styled: text_title,
        title,
        text_muted,
        child_text,
        paint: style.as_ref().and_then(|style| {
            paint(index, div_child_div, style)
                .map_err(|error| kept("Cards", error))
                .ok()
        }),
        style,
        listen,
        controls: controls(index, &setters, action_row, div_child_div)
            .map_err(|error| kept("Buttons and switches", error))
            .ok(),
        inline: inline::find(index, text_title, text_muted, title)
            .map_err(|error| kept("Icons and links in text", error))
            .ok(),
    })
}
