//! Locates Discord's collapsed chat message grouping helper.
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};

/// The message-grouping function called by the virtualized chat item renderer.
pub fn find(index: &Index) -> Result<usize, String> {
    if index.users(b"HIDDEN_SPAM_MESSAGE_COUNT").is_empty() {
        return Err("hidden spam message label not found".into());
    }
    let mut callees: Vec<usize> = index
        .users(b"chat-held-collapsed")
        .into_iter()
        .flat_map(|render| index.calls(render))
        .filter(|&(_, callee)| {
            index
                .function(callee)
                .is_some_and(|range| (0x100..0x300).contains(&(range.len() as u32)))
                && is_group(&index.code(callee))
        })
        .map(|(_, callee)| callee)
        .collect();
    callees.sort_unstable();
    callees.dedup();
    one(callees, "the held chat message grouping helper")
}

/// Matches the message-grouping helper that writes `kind` at offset `0x18` of its
/// out-pointer argument.
fn is_group(code: &[Instruction]) -> bool {
    let checks_none = code.windows(5).any(|some| {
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
    if !checks_none {
        return false;
    }
    let mut stores_kind = false;
    trace(code, |one, held| {
        stores_kind |= one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_displacement64() == 0x18
            && one.op1_register() == Register::AL
            && held.get(one.memory_base()) == Some(Value::Argument(0, 0));
    });
    stores_kind
}
