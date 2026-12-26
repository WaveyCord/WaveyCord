//! Whose name has a crown in a server's member list.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

/// `crowned(server) -> (bool, owner)`: whether to show who owns the server, and their id
/// either way. They are not shown if a role of administrators is listed by itself.
pub fn find(index: &Index) -> Result<usize, String> {
    one(index.search(0x60..0x200, crowned), "who has a crown")
}

/// Calls nothing, asks each role for a permission, and gives the same word of the server
/// however that went.
fn crowned(code: &[Instruction]) -> bool {
    const ADMINISTRATOR: u32 = 1 << 3;
    let with = |mnemonic, number: u32| {
        code.iter().any(|one| {
            one.mnemonic() == mnemonic && one.try_immediate(1).ok() == Some(number.into())
        })
    };
    let owners = code
        .iter()
        .filter(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == Register::RDX
                && one.op1_kind() == OpKind::Memory
                && one.memory_base() == Register::RDI
                && one.memory_index() == Register::None
        })
        .map(Instruction::memory_displacement64)
        .collect::<Vec<_>>();
    let ends = code.iter().filter(|one| one.mnemonic() == Mnemonic::Ret);
    !code.iter().any(|one| one.mnemonic() == Mnemonic::Call)
        && with(Mnemonic::And, ADMINISTRATOR)
        && with(Mnemonic::Shr, ADMINISTRATOR.trailing_zeros())
        && !owners.is_empty()
        && owners.len() == ends.count()
        && owners.iter().all(|owner| *owner == owners[0])
}
