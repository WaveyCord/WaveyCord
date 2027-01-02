//! What draws the items of the server list.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Rail {
    /// `draw(out, &rail, number, ..) -> out` of an element, for one item.
    pub draw: usize,
    /// Where the rail keeps its items: a pointer, then how many there are.
    pub items: usize,
}

/// An item is this large, and starts with its kind as a `u32`.
pub const ITEM: usize = 16;
/// The kind of the button for direct messages, which is always there.
pub const HOME: u32 = 0;

pub fn find(index: &Index, into_any: usize) -> Result<Rail, String> {
    let all = index.users(b"rail-home");
    let matching = all
        .iter()
        .copied()
        .filter(|&draw| {
            let calls = index.calls(draw);
            calls.iter().any(|&(_, callee)| callee == into_any)
        })
        .collect::<Vec<_>>();
    let candidates = if matching.is_empty() { all } else { matching };
    let draw = one(candidates, "what draws the server list")?;

    // It compares the number with the count, then goes by the kind.
    let code = index.code(draw);
    let start = &code[..code.len().min(40)];
    let field = |one: &Instruction, mnemonic: Mnemonic| {
        (one.mnemonic() == mnemonic && one.memory_base() == Register::RSI)
            .then(|| one.memory_displacement64() as usize)
    };
    let count = start
        .iter()
        .filter(|one| one.op0_register() == Register::RDX)
        .find_map(|one| field(one, Mnemonic::Cmp));
    let items = start.iter().find_map(|one| {
        let at = field(one, Mnemonic::Mov)?;
        (Some(at + 8) == count).then_some(at)
    });
    let steps = start.iter().any(|one| {
        one.mnemonic() == Mnemonic::Shl
            && one.op1_kind() == OpKind::Immediate8
            && 1_usize.checked_shl(one.immediate(1) as u32) == Some(ITEM)
    });
    let kind = start.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.memory_base() == Register::RAX
            && one.memory_index() != Register::None
            && one.memory_displacement64() == 0
            && one.memory_size().size() == 4
    });
    if !steps || !kind {
        return Err("the server list's items are laid out differently".into());
    }
    let items = items.ok_or("the server list's items not found")?;
    Ok(Rail { draw, items })
}
