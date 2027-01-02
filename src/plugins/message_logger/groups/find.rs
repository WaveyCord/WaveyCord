//! The messages that Discord collapses into one line, as those of people who are blocked:
//! what says so of a message, and what says so to the user.
use crate::engine::{
    find::{calling, message::COUNTED},
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Groups {
    /// `fill(out, client, &message, ..) -> out`, what a row shows of a message.
    pub fill: usize,
    /// Where that has the kind of group the message goes in, if any.
    pub kind: usize,
    /// `said(out, kind, count, ..) -> out`, the text for a group.
    pub said: usize,
    /// `label(out, kind, count, ..) -> out`, its icon and that text.
    pub label: usize,
}

/// The name of the text for those who are blocked.
pub const BLOCKED: &[u8] = b"BLOCKED_MESSAGE_COUNT";

pub fn find(index: &Index) -> Result<Groups, String> {
    let group = one(
        index.search(0x100..0x300, |code| {
            kinds(code).len() >= 2 && stores_kind(code)
        }),
        "what tells the group of a message",
    )?;
    let code = index.code(group);
    let kind = one(kinds(&code), "where a row has its kind of group")?;
    // A group is told apart by the id of its first message.
    let given = stores_id(&code).ok_or("a group has no id")?;
    let id = code[..given]
        .iter()
        .rev()
        .find(|one| one.op0_register() == code[given].op1_register())
        .map(|one| one.memory_displacement64() as usize)
        .ok_or("where a row has its message's id not found")?;
    let filled = index
        .search(0x300..0xC00, |code| writes(code, id - COUNTED))
        .into_iter()
        .filter_map(|function| fills(index, function, kind - COUNTED));
    let fill = one(filled.collect(), "what fills a row")?;
    let said = one(index.users(BLOCKED), "the text for a group")?;
    let iconed = calling(index, said).into_iter().filter(|&function| {
        index.code(function).iter().any(|one| {
            one.mnemonic() == Mnemonic::Movzx
                && one.memory_size().size() == 2
                && one.memory_index_scale() == 2
        })
    });
    Ok(Groups {
        fill,
        kind: kind - COUNTED,
        said,
        label: one(iconed.collect(), "the label of a group")?,
    })
}

/// Where `code` looks for a kind, and has the first one stand in if none is there but the
/// author is blocked.
fn kinds(code: &[Instruction]) -> Vec<usize> {
    let looks = |some: &&[Instruction]| {
        some[0].mnemonic() == Mnemonic::Movzx
            && some[0].memory_size().size() == 1
            && some[1].mnemonic() == Mnemonic::Cmp
            && some[1]
                .try_immediate(1)
                .is_ok_and(|none| none as u8 == 0xFF)
            && some[2].flow_control() == FlowControl::ConditionalBranch
            && some[3].try_immediate(1).ok() == Some(1)
            && some[4].mnemonic() == Mnemonic::Cmp
            && some[4].op0_kind() == OpKind::Memory
            && some[4].try_immediate(1).ok() == Some(0)
    };
    let found = code.windows(5).filter(looks);
    found
        .map(|some| some[0].memory_displacement64() as usize)
        .collect()
}

/// Whether `code` stores the group kind (`al`) at offset `0x18` of its first argument.
fn stores_kind(code: &[Instruction]) -> bool {
    let mut found = false;
    trace(code, |one, held| {
        found |= one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_displacement64() == 0x18
            && one.op1_register() == Register::AL
            && held.get(one.memory_base()) == Some(Value::Argument(0, 0));
    });
    found
}

/// Where `code` stores a register as the group's id at offset `8` of its first argument.
fn stores_id(code: &[Instruction]) -> Option<usize> {
    let mut found = None;
    let mut at = 0;
    trace(code, |one, held| {
        if found.is_none()
            && one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Register
            && one.memory_displacement64() == 8
            && held.get(one.memory_base()) == Some(Value::Argument(0, 0))
        {
            found = Some(at);
        }
        at += 1;
    });
    found
}

/// Whether `code` writes a whole register at this offset of its first argument.
fn writes(code: &[Instruction], at: usize) -> bool {
    let mut found = false;
    trace(code, |one, held| {
        found |= one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Register
            && one.memory_size().size() == 8
            && one.memory_displacement64() as usize == at
            && held.get(one.memory_base()) == Some(Value::Argument(0, 0));
    });
    found
}

/// What makes the first part of what `function` gives, if the kind is in there: it goes
/// on the stack, and is moved from there.
fn fills(index: &Index, function: usize, kind: usize) -> Option<usize> {
    let mut made = Vec::new();
    let mut found = None;
    trace(&index.code(function), |one, held| {
        if one.mnemonic() != Mnemonic::Call {
            return;
        }
        if held.argument(0) == Some(Value::Argument(0, 0))
            && let (Some(Value::Stack(from)), Some(Value::Number(size))) =
                (held.argument(1), held.argument(2))
            && size as usize > kind
        {
            let last = made.iter().rev().find(|(at, _)| *at == from);
            found = found.or(last.map(|(_, callee)| *callee));
        }
        if let (Some(Value::Stack(at)), Some(callee)) = (held.argument(0), index.callee(one)) {
            made.push((at, callee));
        }
    });
    found
}
