//! What the badge of a server tells of who is in its voice channels.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

/// There is nothing to tell, as the badge keeps it.
const NONE: u64 = 0xFF << 56;

/// The call that asks `muted(state, server) -> bool`, after which a server that is muted
/// has nothing to tell.
pub fn find(index: &Index) -> Result<usize, String> {
    let tells = |code: &[Instruction]| {
        code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.try_immediate(1).ok() == Some(NONE)
        })
    };
    let found = index
        .search(0x800..0x2000, tells)
        .into_iter()
        .flat_map(|function| {
            let code = index.code(function);
            let asks = (0..code.len()).filter(|&at| asks(&code[at..]));
            asks.map(|at| code[at].ip() as usize).collect::<Vec<_>>()
        });
    one(found.collect(), "whether a muted server has a badge")
}

/// A call, after which all that the badge would tell is emptied, before its answer is
/// looked at.
fn asks(code: &[Instruction]) -> bool {
    let after = &code[1..code.len().min(14)];
    let answer = |one: &Instruction| {
        one.mnemonic() == Mnemonic::Test
            && one.op0_register() == Register::AL
            && one.op1_register() == Register::AL
    };
    let empties = |one: &&Instruction| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Register
            && one.try_immediate(1).ok() == Some(0)
    };
    code[0].mnemonic() == Mnemonic::Call
        && after
            .iter()
            .position(answer)
            .is_some_and(|at| after[..at].iter().filter(empties).count() >= 3)
}
