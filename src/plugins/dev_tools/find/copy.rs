//! What puts a text on the clipboard.
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, OpKind};

/// `copy(text, app)`, which takes the `String` over. It is what the log of the developer tools
/// is copied with: it makes an item, has the platform keep it, and lets that go on by itself.
pub fn copy(index: &Index) -> Result<usize, String> {
    let log = index.naming("/devtools/panels/overlay/logging.rs");
    let found = log.into_iter().filter(|&function| {
        let calls: Vec<_> = index
            .calls(function)
            .into_iter()
            .filter(|&(_, callee)| index.function(callee).is_some())
            .collect();
        let [_, (_, write), _] = calls[..] else {
            return false;
        };
        // The platform is only known by its table.
        index
            .code(write)
            .into_iter()
            .rev()
            .find(|one| !matches!(one.mnemonic(), Mnemonic::Nop | Mnemonic::Int3))
            .is_some_and(|last| {
                last.mnemonic() == Mnemonic::Jmp
                    && last.op0_kind() == OpKind::Memory
                    && !last.is_ip_rel_memory_operand()
            })
    });
    one(found.collect(), "what copies a text")
}
