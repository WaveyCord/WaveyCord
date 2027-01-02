//! What has a node send a command when it is clicked, and the command that is about one
//! message, which the message list takes.
use super::message::{COMMAND_MESSAGE, Messages};
use crate::engine::{
    index::Index,
    trace::{Value, trace},
};
use iced_x86::{Mnemonic, OpKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Clicks {
    /// `click(node, &command) -> node`, which takes both.
    pub click: usize,
    /// How large a command is, in bytes.
    pub size: usize,
    /// What such a command opens with, before the message's id.
    pub tags: [u64; 2],
    /// Mask of the significant bytes in the first tag word.
    pub tag_mask: u64,
}

/// Largest command size we allocate on the stack when synthesizing a click.
pub const MAX_COMMAND: usize = 0x100;

pub fn find(index: &Index, messages: &Messages) -> Result<Clicks, String> {
    let code = index.code(messages.toolbar.button);
    let site = code
        .iter()
        .position(|one| one.ip() as usize == messages.toolbar.attach)
        .ok_or("a message button attaches no command")?;
    let boxes = index
        .callee(&code[site])
        .ok_or("what boxes a command not found")?;
    // The command is its third argument.
    let size = command_size(index, boxes, 2).ok_or("a command has another size")?;
    let click = index
        .search(0x80..0x200, |code| {
            // Tells most apart at a glance: hardly any have to be followed in full.
            let sized = code.iter().any(|one| {
                one.op_count() == 2
                    && one.op1_kind() == OpKind::Immediate32
                    && one.immediate32() as usize == size
            });
            sized && code.iter().any(|one| one.mnemonic() == Mnemonic::Call)
        })
        .into_iter()
        .filter(|&function| moves(index, function, 1, size))
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("what has a node send a command not found")?;
    // The tags are written around the id, right before the command is given away.
    let near = &code[site.saturating_sub(16)..site];
    let first = near.iter().rev().find_map(|one| {
        let bytes = one.memory_size().size();
        (one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && matches!(bytes, 1 | 2 | 4 | 8)
            && one.memory_displacement64() == 0)
            .then(|| {
                let mask = if bytes == 8 {
                    u64::MAX
                } else {
                    (1_u64 << (bytes * 8)) - 1
                };
                Some((one.memory_base(), one.try_immediate(1).ok()? & mask, mask))
            })
            .flatten()
    });
    let (base, first, tag_mask) = first.ok_or("the first tag of a command not found")?;
    let second = near
        .iter()
        .rev()
        .find(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.memory_base() == base
                && one.memory_displacement64() == 8
        })
        .and_then(|store| {
            near.iter()
                .rev()
                .find(|one| one.op0_register() == store.op1_register())
        })
        .and_then(|one| one.try_immediate(1).ok())
        .ok_or("the second tag of a command not found")?;
    Ok(Clicks {
        click,
        size,
        tags: [first, second],
        tag_mask,
    })
}

/// The byte size moved out of argument `number` in `function`, if unambiguous and within
/// bounds.
fn command_size(index: &Index, function: usize, number: usize) -> Option<usize> {
    let mut sizes = Vec::new();
    trace(&index.code(function), |one, held| {
        if one.mnemonic() == Mnemonic::Call
            && held.argument(1) == Some(Value::Argument(number, 0))
            && let Some(Value::Number(size)) = held.argument(2)
            && let Ok(size) = usize::try_from(size)
            && (COMMAND_MESSAGE + size_of::<u64>()..=MAX_COMMAND).contains(&size)
            && size.is_multiple_of(size_of::<u64>())
        {
            sizes.push(size);
        }
    });
    sizes.sort_unstable();
    sizes.dedup();
    (sizes.len() == 1).then(|| sizes[0])
}

/// Whether `function` moves `size` bytes out of its argument `number`.
fn moves(index: &Index, function: usize, number: usize, size: usize) -> bool {
    let mut found = false;
    trace(&index.code(function), |one, held| {
        found |= one.mnemonic() == Mnemonic::Call
            && held.argument(1) == Some(Value::Argument(number, 0))
            && held.argument(2) == Some(Value::Number(size as u64));
    });
    found
}
