//! What draws the name line of a message: the name, the role icon and the badges.
use crate::engine::{index::Index, one};
use iced_x86::{Code, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Header {
    /// `draw(out, &line, window, app) -> out` of an element.
    pub draw: usize,
    /// Where the line keeps its message, an `Arc`.
    pub message: usize,
    /// The short jump to making this for an author with the last of its parts. One
    /// without any skips it, unless this always jumps.
    pub any: usize,
}

/// `jne` and `jmp`, by a byte.
pub const JUMPS: [u8; 2] = [0x75, 0xEB];

/// `row` is what builds a message. `id` is where an `Arc` of a message has its id, its counts included.
pub fn find(index: &Index, row: usize, id: usize, into_any: usize) -> Result<Header, String> {
    let icons = index.users(b"author-role-icon");
    let icons = icons.into_iter().collect::<BTreeSet<_>>();
    let lines = index.users(b"leaderboard-badge").into_iter();
    let lines = lines.filter(|&line| {
        let calls = index.calls(line);
        calls.iter().any(|(_, callee)| icons.contains(callee))
            && calls.iter().any(|&(_, callee)| callee == into_any)
    });
    let draw = one(lines.collect(), "a message's name line")?;

    // It reads the id through the message, which it read off its second argument.
    let code = index.code(draw);
    let line = code
        .iter()
        .find(|one| one.mnemonic() == Mnemonic::Mov && one.op1_register() == Register::RSI)
        .map(|one| one.op0_register())
        .ok_or("the name line keeps nothing")?;
    let mut found = Vec::new();
    for (at, one) in code.iter().enumerate() {
        let reads = one.mnemonic() == Mnemonic::Mov
            && one.op1_kind() == OpKind::Memory
            && one.memory_displacement64() == id as u64;
        if !reads || one.memory_base() == Register::RSP {
            continue;
        }
        let from = code[..at].iter().rev().find(|before| {
            before.mnemonic() == Mnemonic::Mov && before.op0_register() == one.memory_base()
        });
        found.extend(
            from.filter(|from| from.memory_base() == line)
                .map(|from| from.memory_displacement64() as usize),
        );
    }
    Ok(Header {
        draw,
        message: one(found, "the message of a name line")?,
        any: any(&index.code(row), &parts(&code, line))?,
    })
}

/// Where the line keeps whether it has each of its parts, which it asks one by one.
fn parts(code: &[Instruction], line: Register) -> Vec<u64> {
    let asks = code.iter().filter(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.memory_base() == line
            && one.memory_size().size() == 1
            && one.immediate(1) == 1
    });
    asks.map(|one| one.memory_displacement64()).collect()
}

/// The row fills in the `parts` after it jumped there for any of them, or else went on
/// to have nothing: `jne some; xor eax, eax; jmp past; some:`, moving a register or two
/// before that jump.
fn any(row: &[Instruction], parts: &[u64]) -> Result<usize, String> {
    /// How far apart the jump and the parts may be.
    const NEAR: usize = 80;
    const MOVES: usize = 2;
    let found = row.windows(2).enumerate().filter(|(at, two)| {
        let [some, nothing] = two else {
            return false;
        };
        let rest = &row[at + 2..];
        let moves = rest.iter().take_while(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.op1_kind() == OpKind::Register
        });
        let moves = moves.count();
        let [past, next, ..] = &rest[moves.min(rest.len())..] else {
            return false;
        };
        let fills = |part: &u64| {
            let after = row[*at..].iter().take(NEAR);
            let mut stores = after.filter(|one| {
                one.op0_kind() == OpKind::Memory
                    && one.memory_size().size() == 1
                    && one.memory_displacement64() == *part
            });
            stores.next().is_some()
        };
        let others = row[at.saturating_sub(12)..*at].iter();
        let others = others
            .filter(|one| one.code() == Code::Jne_rel8_64 && one.near_branch_target() == next.ip());
        some.code() == Code::Jne_rel8_64
            && some.near_branch_target() == next.ip()
            && nothing.mnemonic() == Mnemonic::Xor
            && nothing.op0_register() == Register::EAX
            && nothing.op1_register() == Register::EAX
            && moves <= MOVES
            && past.mnemonic() == Mnemonic::Jmp
            && others.count() >= 3
            && parts.len() >= 3
            && parts.iter().all(fills)
    });
    let found = found.map(|(_, two)| two[0].ip() as usize).collect();
    one(found, "what skips the name line of most messages")
}
