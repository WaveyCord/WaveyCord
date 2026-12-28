//! What tells who is signed in.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

/// `current(&client) -> Option<u64>`, the id of the user.
///
/// It locks the state of the client that it is given, and takes the id out of the user that
/// is kept there, if there is one. Every crate that asks has a copy of its own, and what
/// they ask for is asked for the most of all there is in the state.
pub fn find(index: &Index) -> Result<usize, String> {
    let asks = index.search(0x40..0x70, |code| place(code).is_some());
    let mut places = BTreeMap::<_, Vec<_>>::new();
    for function in asks {
        let code = index.code(function);
        if let Some(place) = place(&code) {
            places
                .entry(place)
                .or_default()
                .push((function, of_client(index, &code)));
        }
    }
    let most = places.values().map(Vec::len).max().unwrap_or_default();
    let place = places
        .iter()
        .filter(|(_, asks)| asks.len() == most)
        .map(|(place, _)| *place);
    let place = one(place.collect(), "the signed-in user")?;
    places[&place]
        .iter()
        .filter(|(_, client)| *client)
        .map(|(function, _)| *function)
        .max_by_key(|&function| (index.callers(function).len(), function))
        .ok_or_else(|| "what gives the signed-in user not found".into())
}

/// Where the user and their id are in what `code` locks, if that is all it asks for.
fn place(code: &[Instruction]) -> Option<(u64, u64)> {
    /// What an option of a user starts with if there is none.
    const NOBODY: u64 = 2;
    let at = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RAX
            && one.memory_size().size() == 4
            && one.memory_displacement64() > 0x100
            && one.try_immediate(1).ok() == Some(NOBODY)
    })?;
    let id = code[at..].iter().take(6).find(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Register
            && one.op1_kind() == OpKind::Memory
            && one.memory_base() == Register::RAX
            && one.memory_size().size() == 8
    })?;
    // Whether there is one, then the id.
    let id = (id.op0_register(), id.memory_displacement64());
    let gives = code.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::RDX
            && one.op1_register() == id.0
    });
    gives.then_some((code[at].memory_displacement64(), id.1))
}

/// Whether `code` starts with taking the state off a client: its first call is of what
/// gives a place in its argument.
fn of_client(index: &Index, code: &[Instruction]) -> bool {
    let first = code
        .iter()
        .enumerate()
        .find_map(|(at, one)| Some((at, index.callee(one)?)));
    first.is_some_and(|(at, callee)| {
        let inner = index.code(callee);
        let body: Vec<_> = inner
            .iter()
            .filter(|one| {
                !matches!(one.mnemonic(), Mnemonic::Nop | Mnemonic::Int3)
                    && !(matches!(one.mnemonic(), Mnemonic::Push | Mnemonic::Pop)
                        && one.op0_register() == Register::RBP)
            })
            .collect();
        let untouched = code[..at]
            .iter()
            .all(|one| one.op0_register() != Register::RDI);
        untouched
            && body.len() == 2
            && body[0].mnemonic() == Mnemonic::Lea
            && body[0].memory_base() == Register::RDI
            && body[1].mnemonic() == Mnemonic::Ret
    })
}
