//! What draws the name line of a message: the name, the role icon and the badges.
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, OpKind, Register};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug)]
pub struct Header {
    /// `draw(out, &line, window, app) -> out` of an element.
    pub draw: usize,
    /// Where the line keeps its message, an `Arc`.
    pub message: usize,
}

/// `id` is where an `Arc` of a message has its id, its counts included.
pub fn find(index: &Index, id: usize, into_any: usize) -> Result<Header, String> {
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
    })
}
