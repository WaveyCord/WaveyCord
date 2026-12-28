//! What gives an element Discord's own tooltip, as the dot of a status has.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Tooltip {
    /// `with_id(out, &div, &id) -> out`. Only what has an id is known to be hovered.
    pub with_id: usize,
    /// `attach(out, &div, &label, further: f32) -> out`.
    pub attach: usize,
    /// Where that puts the element.
    pub element: usize,
}

pub fn find(index: &Index) -> Result<Tooltip, String> {
    let named = index.users(b"STATUS_DND");
    let mut names = index.users(b"Do Not Disturb");
    names.retain(|name| named.contains(name));
    let mut found = Vec::new();
    for dot in index.naming("components/avatar_status.rs") {
        let code = index.code(dot);
        let calls = |one: &Instruction, to: &[usize]| {
            index.callee(one).is_some_and(|callee| to.contains(&callee))
        };
        let Some(at) = code.iter().position(|one| calls(one, &names)) else {
            continue;
        };
        // Right after getting the status's name, it is attached with nothing else.
        let next = &code[at + 1..code.len().min(at + 22)];
        let Some(end) = next.iter().position(|one| index.callee(one).is_some()) else {
            continue;
        };
        let more = |one: &Instruction| {
            [Register::RCX, Register::ECX].contains(&one.op0_register())
                && one.op0_kind() == OpKind::Register
        };
        if next[..end].iter().any(more) {
            continue;
        }
        // Whether there is more to take apart is asked where the result starts; if that drop is
        // not inlined, the element is copied from an offset past the return slot on the stack.
        let element = next[end..]
            .iter()
            .find_map(|one| {
                let before = one.memory_displacement64().cast_signed();
                (one.mnemonic() == Mnemonic::Cmp
                    && one.memory_size().size() == 1
                    && one.memory_base() != Register::RSP
                    && (-0x100..0).contains(&before))
                .then(|| before.unsigned_abs() as usize)
            })
            .or_else(|| {
                let out = next[..end].iter().rev().find_map(|one| {
                    (one.mnemonic() == Mnemonic::Lea
                        && one.op0_register() == Register::RDI
                        && one.memory_base() == Register::RSP)
                        .then(|| one.memory_displacement64())
                })?;
                next[end + 1..].iter().take(6).find_map(|one| {
                    (one.mnemonic() == Mnemonic::Lea
                        && one.op0_register() == Register::RSI
                        && one.memory_base() == Register::RSP)
                        .then(|| one.memory_displacement64().checked_sub(out))
                        .flatten()
                        .filter(|&at| (1..0x100).contains(&at))
                        .map(|at| at as usize)
                })
            });
        let ids = code[..at].iter().filter_map(|one| index.callee(one));
        let ids = ids.filter(|&callee| takes_id(&index.code(callee)));
        if let (Some(attach), Some(element)) = (index.callee(&next[end]), element) {
            found.extend(ids.map(|with_id| (with_id, attach, element)));
        }
    }
    let (with_id, attach, element) = one(found, "what attaches a tooltip")?;
    Ok(Tooltip {
        with_id,
        attach,
        element,
    })
}

/// Whether `code` starts by copying an id, of 0x28 bytes, off its third argument, and then
/// replaces the one that there is, if any.
fn takes_id(code: &[Instruction]) -> bool {
    let start = &code[..code.len().min(32)];
    let reads = |at, size| {
        start.iter().any(|one| {
            one.op1_kind() == OpKind::Memory
                && one.memory_base() == Register::RDX
                && one.memory_displacement64() == at
                && one.memory_size().size() == size
        })
    };
    let pair = |at| reads(at, 16) || (reads(at, 8) && reads(at + 8, 8));
    let replaces = |one: &Instruction| {
        one.mnemonic() == Mnemonic::Cmp
            && one.memory_size().size() == 1
            && one.memory_base() == Register::RAX
    };
    pair(0) && pair(0x10) && reads(0x20, 8) && start.iter().any(replaces)
}
