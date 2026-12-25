//! A modal's own parts.
use crate::engine::{
    index::Index,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

pub(super) fn most_used(
    index: &Index,
    found: impl IntoIterator<Item = usize>,
    what: &str,
) -> Result<usize, String> {
    found
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or_else(|| format!("{what} not found"))
}

/// How many bytes `function`, a short one, moves in the end.
pub(super) fn moved(index: &Index, function: usize) -> Option<u32> {
    if index.function(function)?.len() > 0x100 {
        return None;
    }
    let mut sizes = index.code(function).into_iter().filter(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::EDX
            && one.op1_kind() == OpKind::Immediate32
    });
    sizes.next_back().map(|one| one.immediate32())
}

/// Whether `function` starts by having `into_any` take its third argument.
pub(super) fn converts(index: &Index, function: usize, into_any: usize) -> bool {
    let mut first = None;
    trace(&index.code(function), |one, held| {
        if let Some(callee) = index.callee(one) {
            first.get_or_insert(
                callee == into_any && held.argument(1) == Some(Value::Argument(2, 0)),
            );
        }
    });
    first == Some(true)
}

/// Where the subtitle and the handler that closes a modal are, by how `code` starts
/// it out: the title is a string, right before the subtitle, which is none. The
/// handlers are the first five things in a row that take two words each.
pub(super) fn parts(code: &[Instruction]) -> Result<(usize, usize), String> {
    const HANDLERS: usize = 5;
    let store = |one: &&Instruction| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RDI
    };
    let title = code
        .iter()
        .find(|one| store(one) && one.op1_kind() == OpKind::Register)
        .map(|one| one.memory_displacement64() as usize + 8)
        .ok_or("a modal's title is set elsewhere")?;
    let none = code.iter().filter(store).any(|one| {
        one.memory_displacement64() as usize == title
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == 0xFF
    });
    let mut empty = code
        .iter()
        .filter(store)
        .filter(|one| one.op1_kind() == OpKind::Immediate32to64 && one.immediate32to64() == 0)
        .map(|one| one.memory_displacement64() as usize)
        .collect::<Vec<_>>();
    empty.sort_unstable();
    let handlers = empty
        .windows(HANDLERS)
        .find(|run| run.windows(2).all(|two| two[1] == two[0] + 0x10))
        .map(|run| run[0])
        .ok_or("a modal's handlers not found")?;
    none.then_some((title, handlers))
        .ok_or_else(|| "a modal's subtitle not found".into())
}
