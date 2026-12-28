//! What the Escape key does.
use super::types::Escape;
use crate::engine::{
    find::calling,
    index::Index,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

/// What the small functions that stop an event clear in the app.
pub(super) fn propagate(index: &Index) -> Result<usize, String> {
    let clears = |one: &Instruction| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == 0
            && one.memory_displacement64() > 0x200
            && [Register::RSI, Register::RDX, Register::RCX].contains(&one.memory_base())
    };
    let mut cleared = BTreeMap::<usize, usize>::new();
    for function in index.search(1..0x30, |code| code.len() < 6 && code.iter().any(clears)) {
        for one in index.code(function).iter().filter(|one| clears(one)) {
            *cleared
                .entry(one.memory_displacement64() as usize)
                .or_default() += 1;
        }
    }
    cleared
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(at, _)| at)
        .ok_or_else(|| "what stops an event not found".into())
}

/// Whatever Escape closes is entered the same way: `join` moves its arguments over
/// for a function that also takes an option, and gives none. The later its kind, the more
/// it covers, and so the sooner it closes: the last that is common is that of whole pages.
pub fn escape(index: &Index) -> Result<Escape, String> {
    const LAST_KIND: u64 = 0x40;
    /// How many functions have to enter something of a kind for it to be common.
    const COMMON: usize = 3;
    let joins = index.search(0x20..0x40, |code| {
        let moves = |to, from| {
            code.iter().take(6).any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_register() == to
                    && one.op1_register() == from
            })
        };
        moves(Register::R9, Register::RDX)
            && moves(Register::R8, Register::RSI)
            && moves(Register::RSI, Register::RDI)
            && code
                .iter()
                .any(|one| one.mnemonic() == Mnemonic::Xor && one.op0_register() == Register::EDX)
    });
    let mut found = Vec::new();
    for join in joins {
        for user in calling(index, join) {
            let mut entered = Vec::new();
            trace(&index.code(user), |one, held| {
                let Some(callee) = index.callee(one) else {
                    return;
                };
                if let (
                    Some(place @ Value::Stack(_)),
                    Some(Value::Address(_)),
                    Some(Value::Number(1..64)),
                    Some(Value::Number(kind @ 0..LAST_KIND)),
                    Some(Value::Stack(_)),
                ) = (
                    held.argument(0),
                    held.argument(1),
                    held.argument(2),
                    held.argument(3),
                    held.argument(4),
                ) {
                    entered.push((place, callee, kind));
                } else if callee == join
                    && let Some(place) = held.argument(0)
                    && let Some(&(_, entry, kind)) =
                        entered.iter().rev().find(|(at, ..)| *at == place)
                {
                    found.push((entry, join, kind));
                }
            });
        }
    }
    found.sort_unstable();
    found.dedup();
    let of = |wanted| found.iter().filter(move |(.., kind)| *kind == wanted);
    let whole = (0..LAST_KIND)
        .rev()
        .find(|&kind| of(kind).count() >= COMMON)
        .ok_or("no kind of what Escape closes is common")?;
    for &(entry, join, kind) in of(whole) {
        // Last, it boxes the closure it is given and stores that box's methods.
        let code = index.code(entry);
        let end = code
            .iter()
            .position(|one| one.flow_control() == FlowControl::Return);
        let methods = code[..end.unwrap_or(0)]
            .iter()
            .rev()
            .filter(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand())
            .map(|one| one.ip_rel_memory_address() as usize)
            .find(|at| {
                index.image.word(at + 0x10) == Some(8)
                    && [0x18, 0x20, 0x28].iter().all(|method| {
                        let method = index.image.word(at + method);
                        method.is_some_and(|method| index.image.is_code(method))
                    })
            });
        if let Some(methods) = methods {
            return Ok(Escape {
                entry,
                join,
                kind: kind as u8,
                methods,
            });
        }
    }
    Err("the stack of what it closes not found".into())
}
