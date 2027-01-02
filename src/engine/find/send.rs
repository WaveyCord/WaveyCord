//! Finds Discord's pre-send content parser, called at the top of every `send_message`
//! path before validation, optimistic local message creation, and HTTP queuing.
use super::calling;
use crate::engine::{index::Index, one};
use iced_x86::{Mnemonic, OpKind};

/// `SUPPRESS_NOTIFICATIONS` (`1 << 12`) returned when `@silent` is stripped.
const SUPPRESS_NOTIFICATIONS: u32 = 1 << 12;

/// `parse_silent(out, ptr, len) -> out`, writing `{ ptr, len, flags }`.
pub fn find(index: &Index) -> Result<usize, String> {
    let strips = index
        .users(b"@silent")
        .into_iter()
        .filter(|&func| index.function(func).is_some_and(|own| own.len() < 0x100));
    let mut found = Vec::new();
    for strip in strips {
        for caller in calling(index, strip) {
            if index.function(caller).is_none_or(|own| own.len() >= 0x80) {
                continue;
            }
            let code = index.code(caller);
            let sets_silent = code.iter().any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op1_kind() == OpKind::Immediate32
                    && one.immediate32() == SUPPRESS_NOTIFICATIONS
            });
            let writes_flags = code.iter().any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.memory_displacement64() == 0x10
            });
            if sets_silent && writes_flags {
                found.push(caller);
            }
        }
    }
    one(found, "the outgoing message parser")
}
