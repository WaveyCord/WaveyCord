//! The rows of a chat: the message each draws, its toolbar, and the clicks on it.
use super::{calling, names_source, node::Nodes};
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Messages {
    /// `row(out, row, ..) -> out`, and where `row` has the message's `Rc`.
    pub row: usize,
    pub shared: usize,
    /// Where a message keeps its id, and its attachments, embeds, stickers and
    /// components, each a `Vec`.
    pub id: usize,
    pub media: [usize; 4],
    /// `serialize(&message, &mut serializer) -> error`, as JSON.
    pub serialize: usize,
    pub toolbar: Toolbar,
    /// `child(node, child) -> node`.
    pub child: usize,
    /// `notify(app, generation, index)`, which draws a view again.
    pub notify: usize,
    /// Where a window has the views being drawn: a pointer, then a length.
    pub drawing: usize,
    /// `animate(window)`, which has the window draw again on its next frame.
    pub animate: usize,
}

/// The buttons over a hovered message. Each is made by one shared function, which
/// attaches the command a click sends, then records where the button is.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Toolbar {
    /// The call of `react(node, shown, &&context) -> node`, the first button.
    pub react: usize,
    /// `button(&&context, id, length, icon, &label, kind, ..) -> node`.
    pub button: usize,
    /// Where the context holds the address of the message's id.
    pub message: usize,
    /// The button's call of `attach(out, &button, &command) -> out`.
    pub attach: usize,
    /// Its call of `record(node, message, kind) -> node`.
    pub record: usize,
    /// What takes the clicks in the message list, before their type is checked.
    pub receive: [usize; 2],
    /// A third click receiver added in newer builds.
    pub extra_receive: Option<usize>,
}

/// Past the two counts of an `Rc`.
pub const COUNTED: usize = 0x10;
/// Where a command holds the message it is about.
pub const COMMAND_MESSAGE: usize = 0x10;
const MEDIA: [&str; 4] = ["attachments", "embeds", "sticker_items", "components"];

pub fn find(index: &Index, nodes: &Nodes) -> Result<Messages, String> {
    let (serialize, id, media) = serializer(index)?;
    let row = index
        .naming("discord-desktop-message-row/src/chat/row_body.rs")
        .into_iter()
        .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
        .ok_or("the message row not found")?;
    let (notify, drawing) = redraw(index)?;
    Ok(Messages {
        row,
        shared: shared(index, row, id)?,
        id,
        media,
        serialize,
        toolbar: toolbar(index, nodes)?,
        child: nodes.child,
        notify,
        drawing,
        animate: animate(index, drawing)?,
    })
}

/// What writes a message as JSON, and where the message has what it writes: a call
/// for each field gives its name, its length, and the field.
pub(super) fn serializer(index: &Index) -> Result<(usize, usize, [usize; 4]), String> {
    const FIRST: &[u8] = b"id";
    let mut found = Vec::new();
    for writer in index.users(b"sticker_items") {
        let mut fields = HashMap::new();
        // The first may be written in place: its name, and then the field by itself.
        let mut first = None;
        trace(&index.code(writer), |one, held| {
            if index.callee(one).is_none() || fields.contains_key(FIRST) {
                // Nothing is given here, or the first is known.
            } else if held.argument(3) == Some(Value::Number(FIRST.len() as u64))
                && let Some(Value::Address(name)) = held.argument(2)
                && index.image.read(name, FIRST.len()) == Some(FIRST)
            {
                first = Some(());
            } else if first.is_some()
                && let Some(Value::Argument(0, at @ 1..)) = held.argument(0)
            {
                fields.insert(FIRST, at as usize);
            }
            if index.callee(one).is_some()
                && let Some(Value::Address(name)) = held.argument(1)
                && let Some(Value::Number(length @ 1..64)) = held.argument(2)
                && let Some(Value::Argument(0, at @ 0..)) = held.argument(3)
                && let Some(name) = index.image.read(name, length as usize)
            {
                fields.insert(name, at as usize);
            }
        });
        let field = |name: &str| fields.get(name.as_bytes()).copied();
        let [
            Some(attachments),
            Some(embeds),
            Some(stickers),
            Some(components),
        ] = MEDIA.map(field)
        else {
            continue;
        };
        let Some(id) = field("id") else { continue };
        // It is only reached through the function that takes a whole message.
        for whole in calling(index, writer) {
            if index.function(whole).is_some_and(|own| own.len() < 0x20) {
                found.push((whole, id, [attachments, embeds, stickers, components]));
            }
        }
    }
    one(found, "what writes a message as JSON")
}

/// Where `row`'s second argument has the `Rc` of the message whose id is at `id`.
fn shared(index: &Index, row: usize, id: usize) -> Result<usize, String> {
    let mut read = BTreeMap::<usize, usize>::new();
    trace(&index.code(row), |one, held| {
        if one.memory_displacement64() as usize == COUNTED + id
            && let Some(Value::Field(1, at @ 1..)) = held.get(one.memory_base())
        {
            *read.entry(at as usize).or_default() += 1;
        }
    });
    one(read.into_keys().collect(), "where a row keeps its message")
}

/// What has a view drawn again, and where a window keeps those being drawn. GPUI's
/// `Window::current_view` only reads the last of them.
fn redraw(index: &Index) -> Result<(usize, usize), String> {
    const WINDOW: &str = "/gpui/src/window.rs";
    let reads = |code: &[Instruction]| {
        let words = code
            .iter()
            .filter(|one| {
                one.memory_base() == Register::RDI && one.memory_displacement64() > 0x1000
            })
            .map(Instruction::memory_displacement64)
            .collect::<Vec<_>>();
        let first = *words.iter().min()?;
        words.contains(&(first + 8)).then_some(first as usize)
    };
    let current = index
        .search(0x10..0x40, |code| reads(code).is_some())
        .into_iter()
        .filter(|&function| names_source(index, function, WINDOW))
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("what gives the view being drawn not found")?;
    let drawing = reads(&index.code(current)).ok_or("the views being drawn not found")?;
    // Nothing of GPUI's windows is called from as many places as this, which
    // takes the two halves of a view's id.
    let halves = |code: &[Instruction]| {
        [Register::ESI, Register::EDX].iter().all(|&half| {
            code.iter().take(16).any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Register
                    && one.op1_register() == half
            })
        })
    };
    let notify = index
        .naming(WINDOW)
        .into_iter()
        .filter(|&function| halves(&index.code(function)))
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("what draws a view again not found")?;
    Ok((notify, drawing))
}

/// What a video has its window draw again with, frame after frame. It sets two
/// flags, tells the log which view asked, and ends in a call to the platform.
fn animate(index: &Index, drawing: usize) -> Result<usize, String> {
    let found = index.search(0x80..0x140, |code| {
        let of_window = |one: &Instruction, at: usize| {
            one.memory_base() == Register::RDI && one.memory_displacement64() as usize == at
        };
        let sets = |one: &&Instruction| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.memory_size().size() == 1
                && one.try_immediate(1).ok() == Some(1)
        };
        code.iter().any(|one| of_window(one, drawing))
            && code.iter().any(|one| of_window(one, drawing + 8))
            && code.iter().filter(sets).count() == 2
            && code
                .iter()
                .filter(sets)
                .any(|one| one.memory_base() == Register::RDI)
            && code.iter().any(|one| {
                one.flow_control() == FlowControl::IndirectBranch
                    && one.op0_kind() == OpKind::Memory
                    && !one.is_ip_rel_memory_operand()
            })
    });
    one(found, "what has a window draw its next frame")
}

fn toolbar(index: &Index, nodes: &Nodes) -> Result<Toolbar, String> {
    /// The fewest buttons a toolbar has had.
    const FEWEST: usize = 4;
    let quick = one(index.users(b"bar-quick-name-"), "the quick reactions")?;
    let bar = one(calling(index, quick), "the message toolbar")?;
    // Every step after the quick reactions makes a button and adds it.
    let steps = index
        .calls(bar)
        .into_iter()
        .skip_while(|&(_, callee)| callee != quick)
        .filter_map(|(site, step)| Some((site, button(index, step, nodes)?)))
        .collect::<Vec<_>>();
    let &(react, button) = steps
        .iter()
        .find(|(_, button)| steps.iter().filter(|(_, other)| other == button).count() >= FEWEST)
        .ok_or("the toolbar's buttons are made in different ways")?;
    let code = index.code(button);
    let (message, sent) = sends(&code)?;
    let calls = |one: &&Instruction| {
        matches!(
            one.flow_control(),
            FlowControl::Call | FlowControl::IndirectCall
        )
    };
    let attached = sent
        + code[sent..]
            .iter()
            .position(|one| calls(&one))
            .ok_or("a message button attaches no command")?;
    // It is the next call given the id itself as its second argument.
    let record = code[attached + 1..]
        .windows(6)
        .find_map(|next| {
            let id = loads(&next[0])
                && next[0].op0_register() == Register::RSI
                && next[0].memory_displacement64() == 0;
            id.then(|| {
                next[1..]
                    .iter()
                    .take_while(|one| {
                        calls(one)
                            || one.op_count() == 0
                            || one.op0_register().full_register() != Register::RSI
                    })
                    .find(calls)
            })
            .flatten()
        })
        .ok_or("a message button records no place")?;
    let (receive, extra_receive) = receivers(index)?;
    Ok(Toolbar {
        react,
        button,
        message,
        attach: code[attached].ip() as usize,
        record: record.ip() as usize,
        receive,
        extra_receive,
    })
}

/// What `step`, or the one function it wraps, calls right before adding a node.
fn button(index: &Index, step: usize, nodes: &Nodes) -> Option<usize> {
    let mut calls = index.calls(step);
    if let [(_, inner)] = calls[..] {
        calls = index.calls(inner);
    }
    let added = calls
        .iter()
        .position(|&(_, callee)| nodes.adds_child(index, callee))?;
    Some(calls.get(added.checked_sub(1)?)?.1)
}

fn loads(one: &Instruction) -> bool {
    one.mnemonic() == Mnemonic::Mov
        && one.op0_kind() == OpKind::Register
        && one.op0_register().size() == 8
        && one.op1_kind() == OpKind::Memory
}

/// Where the first argument of `code` has the address of an id that is put in a
/// command, and where in `code` that is done.
fn sends(code: &[Instruction]) -> Result<(usize, usize), String> {
    const SOON: usize = 8;
    let mut found = Vec::new();
    let mut at = 0;
    trace(code, |one, held| {
        if loads(one)
            && one.memory_displacement64() == 0
            && let Some(Value::Field(0, slot @ 0..)) = held.get(one.memory_base())
            && let Some(stored) = code[at + 1..].iter().take(SOON).position(|next| {
                next.mnemonic() == Mnemonic::Mov
                    && next.op0_kind() == OpKind::Memory
                    && next.memory_displacement64() as usize == COMMAND_MESSAGE
                    && next.op1_register() == one.op0_register()
            })
        {
            found.push((slot as usize, at + 1 + stored));
        }
        at += 1;
    });
    one(found, "the message in a button's command")
}

/// The two or three functions that take a click as their fourth argument and hand it to
/// the one that checks it is meant for the message list.
fn receivers(index: &Index) -> Result<([usize; 2], Option<usize>), String> {
    const CLICK: &[u8] = b"discord_desktop_app_api::ui::message_row::MessagesMsg";
    let found = index
        .users(CLICK)
        .into_iter()
        .filter_map(|check| {
            let receive = calling(index, check)
                .into_iter()
                .filter(|&function| {
                    let mut hands = false;
                    trace(&index.code(function), |one, held| {
                        hands |= index.callee(one) == Some(check)
                            && held.argument(0) == Some(Value::Argument(3, 0));
                    });
                    hands
                })
                .collect::<Vec<_>>();
            match receive[..] {
                [first, second] => Some(([first, second], None)),
                [first, second, third] => Some(([first, second], Some(third))),
                _ => None,
            }
        })
        .collect();
    one(found, "what takes the clicks on messages")
}
