//! Locates Discord's collapsed chat message views, its incoming message handler, and its
//! relationship lookups.
use crate::engine::{find::calling, index::Index, one};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Toggle {
    /// `render(out, this, props, ..) -> out`, which draws a collapsed group row.
    pub render: usize,
    /// Where `props` holds the collapsed group kind.
    pub kind: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Incoming {
    /// `handle(out, state, event, effects) -> out` for `MESSAGE_CREATE`.
    pub message_create: usize,
    /// `is_blocked(state, user_id) -> bool`.
    pub is_blocked: usize,
    /// `is_ignored(state, user_id) -> bool`.
    pub is_ignored: usize,
}

/// The collapsed-group renderer registered for the chat timeline.
pub fn toggle(index: &Index) -> Result<Toggle, String> {
    let inner = one(
        index.users(b"collapsed-toggle"),
        "what draws a collapsed message toggle",
    )?;
    let label = label(index)?;
    let kind = kind_offset(index, inner, label)?;
    let callers = calling(index, inner);
    let render = if callers.len() == 1 && !index.slots(callers[0]).is_empty() {
        callers[0]
    } else if !index.slots(inner).is_empty() {
        inner
    } else {
        return Err("the collapsed message toggle entry not found".into());
    };
    Ok(Toggle { render, kind })
}

/// The call to message grouping inside the virtualized chat item renderer.
pub fn held(index: &Index) -> Result<usize, String> {
    let calls = index
        .users(b"chat-held-collapsed")
        .into_iter()
        .flat_map(|render| index.calls(render))
        .filter(|&(_, callee)| {
            index
                .function(callee)
                .is_some_and(|range| (0x100..0x300).contains(&(range.len() as u32)))
                && is_group(&index.code(callee))
        })
        .map(|(site, _)| site)
        .collect();
    one(calls, "where held chat items group collapsed messages")
}

/// The state-core `MESSAGE_CREATE` handler and its blocked/ignored relationship queries.
pub fn incoming(index: &Index) -> Result<Incoming, String> {
    let message_create = dispatch_handler(index, b"MESSAGE_CREATE")?;
    let (rel_ignored, is_ignored, map_len) = state_is_ignored(index)?;
    let is_blocked = state_is_blocked(index, rel_ignored, map_len)?;
    Ok(Incoming {
        message_create,
        is_blocked,
        is_ignored,
    })
}

fn label(index: &Index) -> Result<usize, String> {
    let said = one(
        index.users(b"BLOCKED_MESSAGE_COUNT"),
        "the text for a group",
    )?;
    let iconed = calling(index, said).into_iter().filter(|&function| {
        index.code(function).iter().any(|one| {
            one.mnemonic() == Mnemonic::Movzx
                && one.memory_size().size() == 2
                && one.memory_index_scale() == 2
        })
    });
    one(iconed.collect(), "the label of a group")
}

/// Finds the byte offset in `rdx` (`props`) whose value is passed as `esi` (`kind`) to `label`.
fn kind_offset(index: &Index, function: usize, label: usize) -> Result<usize, String> {
    let code = index.code(function);
    let call_at = code
        .iter()
        .position(|one| index.callee(one) == Some(label))
        .ok_or("the collapsed toggle does not call the group label")?;
    let before = &code[..call_at];
    let src_reg = before
        .iter()
        .rev()
        .take(16)
        .find(|one| {
            one.mnemonic() == Mnemonic::Movzx
                && one.op0_register() == Register::ESI
                && one.op1_kind() == OpKind::Register
                && one.op1_register().size() == 1
        })
        .map(Instruction::op1_register)
        .ok_or("where the collapsed toggle passes the group kind not found")?;
    let offsets = before
        .iter()
        .filter(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.op0_register() == src_reg
                && one.op1_kind() == OpKind::Memory
                && one.memory_base() == Register::RDX
                && one.memory_size().size() == 1
        })
        .map(|one| one.memory_displacement64() as usize)
        .collect();
    one(offsets, "where collapsed toggle props hold the group kind")
}

/// Matches the message-grouping helper that writes `kind` at `[rdi + 0x18]`.
fn is_group(code: &[Instruction]) -> bool {
    let stores_kind = code.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RDI
            && one.memory_displacement64() == 0x18
            && one.op1_register() == Register::AL
    });
    let checks_blocked = code.windows(5).any(|some| {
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
    });
    stores_kind && checks_blocked
}

/// Finds a `(&str, fn)` entry for `name` in the state-core event dispatch table.
fn dispatch_handler(index: &Index, name: &[u8]) -> Result<usize, String> {
    let mut handlers = Vec::new();
    for text in index.text(name) {
        for slot in index.words(text) {
            if index.image.word(slot + 8) != Some(name.len()) {
                continue;
            }
            if let Some(target) = index.image.word(slot + 16)
                && index.image.is_code(target)
            {
                handlers.push(target);
            }
        }
    }
    one(handlers, "what handles incoming messages in the store")
}

/// Candidates for `Relationship::is_ignored(&self) -> bool`:
/// `cmp byte ptr [rdi+X], 2; setne al; and al, byte ptr [rdi+Y]; ret`.
fn relationship_is_ignored(index: &Index) -> Vec<usize> {
    index.search(8..32, |code| {
        code.len() == 4
            && code[0].mnemonic() == Mnemonic::Cmp
            && code[0].op0_kind() == OpKind::Memory
            && code[0].memory_base() == Register::RDI
            && code[0].memory_size().size() == 1
            && code[0].try_immediate(1).ok() == Some(2)
            && code[1].mnemonic() == Mnemonic::Setne
            && code[1].op0_register() == Register::AL
            && code[2].mnemonic() == Mnemonic::And
            && code[2].op0_register() == Register::AL
            && code[2].op1_kind() == OpKind::Memory
            && code[2].memory_base() == Register::RDI
            && code[2].memory_size().size() == 1
            && code[3].mnemonic() == Mnemonic::Ret
    })
}

/// Finds `Relationship::is_ignored`, `StateCore::is_ignored(&self, user_id: u64) -> bool`,
/// and the offset of the relationships map length inside `StateCore`.
fn state_is_ignored(index: &Index) -> Result<(usize, usize, u64), String> {
    let mut found = Vec::new();
    for rel_ignored in relationship_is_ignored(index) {
        for function in calling(index, rel_ignored) {
            let Some(range) = index.function(function) else {
                continue;
            };
            if !(0x100..0x180).contains(&(range.len() as u32)) {
                continue;
            }
            let code = index.code(function);
            let Some(map_len) = map_len_offset(&code) else {
                continue;
            };
            if !checks_blocked_entry(&code) {
                found.push((rel_ignored, function, map_len));
            }
        }
    }
    one(found, "what checks whether a user is ignored")
}

/// Finds `StateCore::is_blocked(&self, user_id: u64) -> bool` using the same relationships
/// map length offset inside `StateCore`.
fn state_is_blocked(index: &Index, rel_ignored: usize, map_len: u64) -> Result<usize, String> {
    let matches = index.search(0x100..0x180, |code| {
        map_len_offset(code) == Some(map_len)
            && !code
                .iter()
                .any(|one| index.callee(one) == Some(rel_ignored))
            && checks_blocked_entry_returning_bool(code)
    });
    one(matches, "what checks whether a user is blocked")
}

/// The displacement in `cmp qword ptr [rdi + disp], 0` near the start of a `StateCore`
/// relationship lookup (which first spills `rsi` to the stack).
fn map_len_offset(code: &[Instruction]) -> Option<u64> {
    let head = &code[..code.len().min(16)];
    let spills_user = head.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RSP
            && one.op1_register() == Register::RSI
    });
    if !spills_user {
        return None;
    }
    head.iter()
        .find(|one| {
            one.mnemonic() == Mnemonic::Cmp
                && one.op0_kind() == OpKind::Memory
                && one.memory_base() == Register::RDI
                && one.memory_size().size() == 8
                && one.try_immediate(1).ok() == Some(0)
                && one.memory_displacement64() > 0x100
        })
        .map(Instruction::memory_displacement64)
}

fn checks_blocked_entry(code: &[Instruction]) -> bool {
    code.iter().any(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_kind() == OpKind::Memory
            && one.memory_size().size() == 1
            && one.memory_displacement64() as i64 == -5
            && one.try_immediate(1).ok() == Some(2)
    })
}

fn checks_blocked_entry_returning_bool(code: &[Instruction]) -> bool {
    code.windows(2).any(|pair| {
        pair[0].mnemonic() == Mnemonic::Cmp
            && pair[0].op0_kind() == OpKind::Memory
            && pair[0].memory_size().size() == 1
            && pair[0].memory_displacement64() as i64 == -5
            && pair[0].try_immediate(1).ok() == Some(2)
            && pair[1].mnemonic() == Mnemonic::Sete
            && pair[1].op0_register() == Register::AL
    })
}
