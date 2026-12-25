//! What tells of presses.
use super::types::Listen;
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

pub(super) fn listen(index: &Index, path: [usize; 2]) -> Result<Listen, String> {
    /// The most code it takes to add a listener.
    const LONGEST: usize = 0x200;
    let grow = one(
        index
            .search(1..0x30, |code| {
                let number = |register, value| {
                    code.iter().any(|one| {
                        one.mnemonic() == Mnemonic::Mov
                            && one.op0_register() == register
                            && one.op1_kind() == OpKind::Immediate32
                            && one.immediate32() == value
                    })
                };
                // Room for one more, aligned to 8, of 16 bytes.
                number(Register::EDX, 1) && number(Register::ECX, 8) && number(Register::R8D, 0x10)
            })
            .into_iter()
            .map(|grow| (std::cmp::Reverse(index.callers(grow).len()), grow))
            .min()
            .into_iter()
            .collect(),
        "the function that grows a list of listeners",
    )?
    .1;
    // `Interactivity`'s own functions take it first. More of them listen for
    // presses than for anything else.
    let mut lists = BTreeMap::<usize, usize>::new();
    for site in index.callers(grow) {
        if index.function(site).is_none_or(|own| own.len() > LONGEST) {
            continue;
        }
        trace(&index.code(site), |one, held| {
            if one.ip() as usize == site
                && let Some(Value::Argument(0, at)) = held.argument(0)
                && let Ok(at) = usize::try_from(at)
                && at < path[1]
            {
                *lists.entry(at).or_default() += 1;
            }
        });
    }
    let listeners = lists
        .iter()
        .max_by_key(|(_, count)| **count)
        .map(|(&at, _)| at)
        .ok_or("no element listens for presses")?;
    let hovered = index
        .search(0x60..0x200, compares_hitbox)
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("the function that tests a hitbox not found")?;
    Ok(Listen {
        listeners,
        grow,
        hovered,
    })
}

/// Whether `code` starts as the test of a hitbox does: against the one that has
/// captured the pointer, if the window has one.
pub(super) fn compares_hitbox(code: &[Instruction]) -> bool {
    let [id, captured, rest @ ..] = code else {
        return false;
    };
    id.mnemonic() == Mnemonic::Mov
        && id.op1_kind() == OpKind::Memory
        && id.memory_base() == Register::RDI
        && id.memory_displacement64() == 0
        && captured.mnemonic() == Mnemonic::Cmp
        && captured.memory_base() == Register::RSI
        && captured.op1_kind() != OpKind::Register
        && rest.iter().take(4).any(|one| {
            one.mnemonic() == Mnemonic::Cmp
                && one.memory_base() == Register::RSI
                && one.memory_displacement64() == captured.memory_displacement64() + 8
                && one.op1_register() == id.op0_register()
        })
}
