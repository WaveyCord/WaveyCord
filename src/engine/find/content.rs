//! What is inside a message: its text with the emojis in it, and its stickers.
use crate::engine::{index::Index, one};
use iced_x86::{FlowControl, Mnemonic, OpKind, Register};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug)]
pub struct Emojis {
    /// Builds a message's text, given the message.
    pub body: usize,
    /// Where what it is given keeps the message's id.
    pub message: usize,
    /// Each makes an emoji's image of the size it is given.
    pub images: [usize; 2],
}

#[derive(Clone, Copy, Debug)]
pub struct Stickers {
    pub draw: usize,
    /// Drops the argument that `draw` takes over.
    pub drop: usize,
}

pub fn emojis(index: &Index) -> Result<Emojis, String> {
    let (body, message) = body(index)?;
    let renderer = renderer(index, body)?;
    Ok(Emojis {
        body,
        message,
        images: images(index, renderer)?,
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
        .filter(|&image| super::calling(index, image) == [renderer])
        .collect::<Vec<_>>();
    found.sort_unstable();
    found.dedup();
    <[usize; 2]>::try_from(found)
        .map_err(|found| format!("{} functions make an emoji's image", found.len()))
}

pub fn stickers(index: &Index) -> Result<Stickers, String> {
    let names = index
        .text(b"sticker-image-")
        .into_iter()
        .flat_map(|at| [at, at - 1]);
    let named = index.referrers(names);
    let mut draws = index.naming("ui/accessories/stickers.rs");
    draws.retain(|function| named.contains(function));
    let draw = one(draws, "what draws a sticker")?;
    let code = index.code(draw);
    let loaded = |one: &iced_x86::Instruction| {
        (one.mnemonic() == Mnemonic::Mov
            && one.op1_kind() == OpKind::Memory
            && one.memory_base() == Register::RSP)
            .then(|| one.memory_displacement64())
    };
    // What it was passed on the stack lies above all that is its own, and
    // unwinding ends in dropping it.
    let passed = code.iter().filter_map(loaded).max();
    let drop = code
        .windows(2)
        .rev()
        .find(|two| {
            two[0].op0_register() == Register::RDI
                && loaded(&two[0]).is_some()
                && loaded(&two[0]) == passed
                && matches!(
                    two[1].flow_control(),
                    FlowControl::Call | FlowControl::IndirectCall
                )
        })
        .and_then(|two| index.callee(&two[1]))
        .ok_or("a sticker takes nothing over")?;
    Ok(Stickers { draw, drop })
}
