//! What is inside a message: its text with the emojis in it, and its stickers.
use super::node::{DRAW, View};
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Emojis {
    /// Builds a message's text, given the message.
    pub body: usize,
    /// Where what it is given keeps the message's id.
    pub message: usize,
    /// Each makes an emoji's image of the size it is given.
    pub images: [usize; 2],
    pub rows: Rows,
}

/// How a chat row has its text drawn: later, once the row itself is done, by
/// `renderer`, with settings that hold the row's own way to draw an emoji.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rows {
    pub renderer: usize,
    /// Where the settings keep the row's callback: its data, then its table.
    pub callback: usize,
    pub table: usize,
    /// What the callback runs. Discord calls it later still.
    pub draw: usize,
    /// Puts a callback in the settings.
    pub give: usize,
}

pub fn emojis(index: &Index) -> Result<Emojis, String> {
    let (body, message) = body(index)?;
    let renderer = renderer(index, body)?;
    Ok(Emojis {
        body,
        message,
        images: images(index, renderer)?,
        rows: rows(index, renderer)?,
    })
}

fn rows(index: &Index, renderer: usize) -> Result<Rows, String> {
    /// The entries of a callback's table ahead of what it runs: how to drop
    /// it, its size, its alignment and how to run it once.
    const AHEAD: usize = 4 * size_of::<usize>();
    const SOON: usize = 6;
    let named = index.naming("discord-desktop-message-row/src/chat/row_body.rs");
    let row = named
        .iter()
        .copied()
        .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
        .ok_or("the message row not found")?;
    // It opens an emoji's popout, whose name begins like this.
    let names = index
        .text(b"message-emoji:")
        .into_iter()
        .flat_map(|at| [at, at - 1]);
    let popouts = index
        .referrers(names)
        .into_iter()
        .flat_map(|name| super::calling(index, name))
        .collect::<HashSet<_>>();
    let draws = named
        .into_iter()
        .filter(|&function| {
            let calls = index.calls(function);
            function != row && calls.iter().any(|(_, callee)| popouts.contains(callee))
        })
        .collect();
    let draw = one(draws, "how a row draws an emoji")?;
    let tables = index
        .slots(draw)
        .into_iter()
        .map(|slot| slot - AHEAD)
        .filter(|&table| index.referrers([table]) == [row])
        .collect();
    let table = one(tables, "a row's emoji callback")?;

    let code = index.code(row);
    let gives = code.iter().enumerate().filter(|(_, one)| {
        one.is_ip_rel_memory_operand() && one.ip_rel_memory_address() as usize == table
    });
    let mut found = gives
        .filter_map(|(at, _)| {
            let next = code[at..].iter().take(SOON);
            next.into_iter().find_map(|one| index.callee(one))
        })
        .flat_map(|give| {
            let code = index.code(give);
            let stores = code.iter().filter(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.op1_kind() == OpKind::Register
                    && one.memory_base() != Register::RSP
            });
            let stores = stores
                .map(|one| one.memory_displacement64() as usize)
                .collect::<Vec<_>>();
            stores
                .windows(2)
                .filter(|two| two[1] == two[0] + size_of::<usize>())
                .map(|two| (give, two[0]))
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    found.sort_unstable();
    found.dedup();
    let (give, callback) = one(found, "where the settings keep a callback")?;
    Ok(Rows {
        renderer,
        callback,
        table,
        draw,
        give,
    })
}

/// The function that builds a message's text, and where it reads the message's id:
/// it names the mark of an edited message after that, and so does a function it
/// calls, which has to agree.
fn body(index: &Index) -> Result<(usize, usize), String> {
    const SOON: usize = 12;
    // A format string opens with the length of its first piece.
    let marks = index.text(b"\x0fmessage-edited-");
    let users = index.referrers(marks.iter().copied());
    let pairs = users
        .iter()
        .filter_map(|&body| {
            let inner = index.calls(body).into_iter().map(|(_, callee)| callee);
            let inner = inner.filter(|callee| *callee != body && users.contains(callee));
            Some((body, inner.min()?))
        })
        .collect();
    let (body, inner) = one(pairs, "what builds a message's text")?;
    let offsets = |function: usize| {
        let code = index.code(function);
        let mut offsets = Vec::new();
        for (at, one) in code.iter().enumerate() {
            if !one.is_ip_rel_memory_operand()
                || !marks.contains(&(one.ip_rel_memory_address() as usize))
            {
                continue;
            }
            for one in &code[at.saturating_sub(SOON)..at] {
                let number = matches!(one.mnemonic(), Mnemonic::Mov | Mnemonic::Add)
                    && one.op0_kind() == OpKind::Register
                    && matches!(
                        one.op1_kind(),
                        OpKind::Immediate32 | OpKind::Immediate32to64
                    );
                let offset = if number {
                    one.immediate(1) as usize
                } else if one.mnemonic() == Mnemonic::Lea && one.memory_base() != Register::RSP {
                    one.memory_displacement64() as usize
                } else {
                    continue;
                };
                if (0x100..0x800).contains(&offset) && offset.is_multiple_of(8) {
                    offsets.push(offset);
                }
            }
        }
        offsets
    };
    let own = one(offsets(body), "a message's id")?;
    if one(offsets(inner), "a message's id")? != own {
        return Err("a message's id is read from two places".into());
    }
    Ok((body, own))
}

/// The function that `body` has build a run of text: the largest of the markup
/// tree's that it reaches.
fn renderer(index: &Index, body: usize) -> Result<usize, String> {
    const DEPTH: usize = 6;
    let tree = index.naming("chat/tree.rs");
    let mut seen = HashSet::from([body]);
    let mut level = vec![body];
    for _ in 0..DEPTH {
        level = level
            .into_iter()
            .flat_map(|function| index.calls(function))
            .map(|(_, callee)| callee)
            .filter(|callee| seen.insert(*callee))
            .collect();
    }
    tree.into_iter()
        .filter(|function| seen.contains(function))
        .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
        .ok_or_else(|| "what builds a run of text not found".into())
}

/// The two functions `renderer` makes an emoji's image with. Nothing else calls
/// them, and it does right after asking for the zoom to size them by.
fn images(index: &Index, renderer: usize) -> Result<[usize; 2], String> {
    let zoom = index.naming("zoom.rs");
    let asks = |function: usize| {
        let calls = index.calls(function);
        calls.iter().any(|(_, callee)| zoom.contains(callee))
    };
    let mut found = index
        .calls(renderer)
        .windows(3)
        .filter(|calls| asks(calls[0].1))
        .map(|calls| calls[2].1)
        .filter(|&image| {
            index.function(image).is_some_and(|own| own.len() < 0x300)
                && super::only_calling(index, image, renderer)
        })
        .collect::<Vec<_>>();
    found.sort_unstable();
    found.dedup();
    <[usize; 2]>::try_from(found)
        .map_err(|found| format!("{} functions make an emoji's image", found.len()))
}

/// What draws the emoji button of the chat bar, as it does each of the others:
/// `button(out, bar, state, window, context) -> out`, with nothing or an element.
pub fn emoji_button(index: &Index) -> Result<usize, String> {
    let labels = index.text(b"CHAT_INPUT_BUTTON_INSERT_EMOJI");
    let users = index.referrers(labels);
    let mut buttons = index.naming("chat/composer_buttons.rs");
    buttons.retain(|button| users.contains(button) && !index.slots(*button).is_empty());
    one(buttons, "the chat bar's emoji button")
}

/// The view that draws a message's stickers.
pub fn stickers(index: &Index) -> Result<View, String> {
    let (_, id, _) = super::message::serializer(index)?;
    let word = |at: usize| index.image.word(at);
    // Other elements are drawn there too, but only a view is boxed with what is
    // made from the message, whose id that copies.
    let mut views = index
        .naming("ui/accessories/stickers.rs")
        .into_iter()
        .flat_map(|draw| index.slots(draw))
        .map(|slot| slot - DRAW[0])
        .filter(|methods| word(methods + DRAW[1]).is_some_and(|draw| index.image.is_code(draw)))
        .flat_map(|methods| {
            let size = word(methods + size_of::<usize>()).unwrap_or(0);
            index
                .referrers([methods])
                .into_iter()
                .flat_map(|boxes| index.calls(boxes))
                .flat_map(|(_, makes)| copied(index, makes, id))
                .filter(|message| message + size_of::<u64>() <= size)
                .map(|message| View { methods, message })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    views.sort_unstable();
    views.dedup();
    one(views, "the view of stickers")
}

/// Where `function` writes what it has just read from `field` of something.
fn copied(index: &Index, function: usize, field: usize) -> Vec<usize> {
    let moves = |one: &Instruction, to: OpKind, from: OpKind| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == to
            && one.op1_kind() == from
            && !matches!(one.memory_base(), Register::RSP | Register::RIP)
    };
    index
        .code(function)
        .windows(2)
        .filter(|two| {
            moves(&two[0], OpKind::Register, OpKind::Memory)
                && two[0].memory_displacement64() as usize == field
                && moves(&two[1], OpKind::Memory, OpKind::Register)
                && two[1].op1_register() == two[0].op0_register()
        })
        .map(|two| two[1].memory_displacement64() as usize)
        .collect()
}
