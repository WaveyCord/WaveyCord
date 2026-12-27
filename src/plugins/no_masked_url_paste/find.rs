//! What makes a masked link of a link that is pasted over selected text.
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, OpKind};

/// `[{}]({})`, as the program keeps it.
const MASKED: &[u8] = b"\x01[\xC0\x02](\xC0\x01)\0";
/// There is no text.
pub const NONE: u64 = u64::MAX;

/// `mask(out, selected, length, pasted, length) -> out`, which gives no text unless what is
/// pasted is a link.
pub fn find(index: &Index) -> Result<usize, String> {
    let makes = |&function: &usize| {
        let code = index.code(function);
        let checks = code.iter().filter(|one| {
            one.mnemonic() == Mnemonic::Cmp
                && one.memory_size().size() == 8
                && one.try_immediate(1).ok() == Some(NONE)
        });
        let gives_none = code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.memory_displacement64() == 0
                && one.try_immediate(1).ok() == Some(NONE)
        });
        checks.count() >= 2 && gives_none
    };
    let mut found = index.users(MASKED);
    found.retain(makes);
    one(found, "what makes a masked link of a pasted one")
}
