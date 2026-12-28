//! Where Discord looks up its theme's colors, and what finds one by its name.
use super::calling;
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Theme {
    /// `colors(&theme) -> &colors`, which everything that is drawn asks.
    pub colors: usize,
    /// `color(&mut colors, name, length) -> Option<&mut u32>`, as `0xRRGGBBAA`.
    pub color: usize,
    /// How many bytes the colors take up.
    pub size: usize,
}

pub fn find(index: &Index) -> Result<Theme, String> {
    // One function reads a color by name and another gives where it is. Only the
    // latter is written through, by what then copies all of them.
    let mut found = Vec::new();
    for named in index.users(b"status-danger") {
        for writer in calling(index, named) {
            let code = index.code(writer);
            let Some(call) = code.iter().position(|one| index.callee(one) == Some(named)) else {
                continue;
            };
            let after = &code[call..];
            let writes = after.iter().take(8).any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.memory_base() == Register::RAX
                    && one.memory_displacement64() == 0
            });
            if let (true, Some(size)) = (writes, after.iter().find_map(copies)) {
                found.push((named, size));
            }
        }
    }
    let (color, size) = one(found, "what finds a color by name")?;

    // A message's row starts by copying the colors it is given.
    let row = index
        .naming("discord-desktop-message-row/src/chat/row_body.rs")
        .into_iter()
        .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
        .ok_or("the message row not found")?;
    let code = index.code(row);
    let gives = code.windows(5).filter_map(|some| {
        let given = index.callee(&some[0])?;
        let small = index.function(given)?.len() < 0x60;
        let copied = some[1..].iter().find_map(copies) == Some(size);
        let from = some[1..].iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == Register::RSI
                && one.op1_register() == Register::RAX
        });
        (small && copied && from).then_some(given)
    });
    Ok(Theme {
        colors: one(gives.collect(), "what gives a theme's colors")?,
        color,
        size,
    })
}

/// How many bytes `one` is about to have copied, if as many as colors may take up.
fn copies(one: &Instruction) -> Option<usize> {
    let size = one.immediate32() as usize;
    (one.mnemonic() == Mnemonic::Mov
        && one.op0_register() == Register::EDX
        && one.op1_kind() == OpKind::Immediate32
        && (0x400..0x4000).contains(&size)
        && size.is_multiple_of(size_of::<u32>()))
    .then_some(size)
}
