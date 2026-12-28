//! What takes deleted messages out of the store: the event that says so, and before that
//! the request of whoever deletes one here.
use crate::engine::find::calling;
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Deletes {
    /// `read(out, &event) -> out`: [`READ`] and which messages a `MESSAGE_DELETE` event
    /// is about, or an error.
    pub read: usize,
    /// `begin(client, channel, message, &edit) -> Option<u64>`, which shows an edit, or
    /// without one a deletion, ahead of the server. `None` is nothing shown ahead.
    pub begin: usize,
    /// `remove(client, channel, message)`, once the server has deleted one that was not
    /// removed ahead.
    pub remove: usize,
}

pub fn find(index: &Index) -> Result<Deletes, String> {
    let (begin, remove) = requests(index)?;
    Ok(Deletes {
        read: reader(index)?,
        begin,
        remove,
    })
}

fn requests(index: &Index) -> Result<(usize, usize), String> {
    // What is shown ahead is kept under this name, by one function that reads it and one
    // that writes it. Those that use both begin, settle or take back one.
    let kept = index.users(b"libdiscord.pending_message_actions");
    let mut uses = kept.iter().map(|&each| calling(index, each));
    let first = uses.next().unwrap_or_default();
    let both = uses.fold(first, |both, next| {
        both.into_iter()
            .filter(|each| next.contains(each))
            .collect()
    });
    let mut found = Vec::new();
    let starts: Vec<_> = both
        .iter()
        .copied()
        .filter(|&each| may_begin_nothing(&index.code(each)))
        .collect();
    let starts = if starts.is_empty() { &both } else { &starts };
    for &begin in starts {
        for deletes in calling(index, begin) {
            let code = index.code(deletes);
            let calls = index.calls(deletes);
            let Some(&(site, _)) = calls
                .iter()
                .find(|&&(site, callee)| callee == begin && passes_no_edit(&code, site))
            else {
                continue;
            };
            let Some(about) = about(&code, site) else {
                continue;
            };
            // It is given the same message, and settling calls it too.
            for &(site, callee) in &calls {
                let settles = both
                    .iter()
                    .any(|&each| index.calls(each).iter().any(|call| call.1 == callee));
                if callee != begin && settles && self::about(&code, site) == Some(about) {
                    found.push((begin, callee));
                }
            }
        }
    }
    one(found, "what deletes a message ahead of the server")
}

/// Whether `code` gives `None` where the edit it was given is none.
fn may_begin_nothing(code: &[Instruction]) -> bool {
    code.windows(6).any(|some| {
        some[0].mnemonic() == Mnemonic::Cmp
            && some[0].op0_kind() == OpKind::Memory
            && some[0].memory_displacement64() == 0
            && some[0]
                .try_immediate(1)
                .is_ok_and(|value| value == u64::MAX)
            && some[1..].iter().any(|one| {
                one.mnemonic() == Mnemonic::Xor
                    && one.op0_register() == Register::EAX
                    && one.op1_register() == Register::EAX
            })
    })
}

/// The instructions that lead to the call at `site`.
fn leading(code: &[Instruction], site: usize) -> &[Instruction] {
    let at = code.partition_point(|one| (one.ip() as usize) < site);
    &code[at.saturating_sub(6)..at]
}

fn passes_no_edit(code: &[Instruction], site: usize) -> bool {
    leading(code, site).iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RCX
            && one.memory_displacement64() == 0
            && one.try_immediate(1).is_ok_and(|value| value == u64::MAX)
    })
}

/// Where the first three arguments of the call at `site` are loaded from.
fn about(code: &[Instruction], site: usize) -> Option<[(Register, u64); 3]> {
    let leading = leading(code, site);
    let from = |argument| {
        let load = leading.iter().rev().find(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == argument
                && one.op1_kind() == OpKind::Memory
        })?;
        Some((load.memory_base(), load.memory_displacement64()))
    };
    Some([
        from(Register::RDI)?,
        from(Register::RSI)?,
        from(Register::RDX)?,
    ])
}

fn reader(index: &Index) -> Result<usize, String> {
    // The dispatcher and what only listens know the event's name too, but the store's
    // parts are reached by table and have the event read for them.
    let all = index.users(b"MESSAGE_DELETE");
    let slotted: BTreeSet<_> = all
        .iter()
        .copied()
        .filter(|&part| !index.slots(part).is_empty())
        .collect();
    let find_in = |parts: &BTreeSet<usize>| {
        let mut readers = Vec::new();
        for &part in parts {
            readers.extend(index.calls(part).into_iter().map(|(_, callee)| callee));
        }
        readers.sort_unstable();
        readers.dedup();
        readers.retain(|&reader| {
            let callers = index.callers(reader).into_iter();
            let callers = callers.filter_map(|site| Some(index.function(site)?.start));
            let callers = callers.collect::<BTreeSet<_>>();
            callers.len() > 1 && callers.is_subset(parts) && reads(&index.code(reader))
        });
        readers
    };
    let mut readers = find_in(&slotted);
    if readers.is_empty() {
        readers = find_in(&all.into_iter().collect());
    }
    one(readers, "what reads deleted messages")
}

/// How what was read opens. An error opens with something else.
pub const READ: u64 = -2_i64 as u64;

/// Whether `code` takes the event's data, and gives [`READ`] with a channel after it and
/// has a list put after that.
fn reads(code: &[Instruction]) -> bool {
    /// The data's address and length come after the name's.
    const DATA: [u64; 2] = [0x10, 0x18];
    const LIST: u64 = 0x10;
    let takes = DATA.iter().all(|&at| {
        code.iter().take(12).any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op1_kind() == OpKind::Memory
                && one.memory_base() == Register::RSI
                && one.memory_displacement64() == at
        })
    });
    let Some(gives) = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate32to64
            && one.immediate32to64() as u64 == READ
            && one.memory_displacement64() == 0
    }) else {
        return false;
    };
    let out = code[gives].memory_base();
    let before = &code[gives.saturating_sub(8)..gives];
    let list = before.iter().any(|one| {
        one.mnemonic() == Mnemonic::Lea
            && one.op0_register() == Register::RDI
            && one.memory_base() == out
            && one.memory_displacement64() == LIST
    });
    let channel = before.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == out
            && one.memory_displacement64() == 8
    });
    takes && list && channel
}
