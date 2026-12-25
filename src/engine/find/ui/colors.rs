//! What paints a box, and with which colors.
use super::types::Paint;
use crate::engine::{find::style::Style, index::Index};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

pub(super) fn paint(index: &Index, child: usize, style: &Style) -> Result<Paint, String> {
    let sizes = |code: &[Instruction]| {
        code.iter()
            .filter(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_register() == Register::EDX
                    && one.op1_kind() == OpKind::Immediate32
            })
            .map(Instruction::immediate32)
            .next_back()
    };
    let div = sizes(&index.code(child)).ok_or("the size of a box is unknown")?;
    // Each moves the box, converts the color it is given, and sets that.
    let painters = index.search(0x30..0xC0, |code| {
        let keeps_color = code.iter().take(8).any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.op1_register() == Register::EDX
        });
        keeps_color && sizes(code) == Some(div)
    });
    let writes = |function: usize, at: usize| {
        index.code(function).iter().any(|one| {
            one.op_count() > 1
                && one.op0_kind() == OpKind::Memory
                && one.memory_base() != Register::RSP
                && one.memory_displacement64() as usize == at
        })
    };
    let painter = |at: usize, what: &str| {
        painters
            .iter()
            .copied()
            .filter(|&function| {
                let calls = index.calls(function);
                // The first may be a copy, which is another library's.
                calls.iter().take(3).any(|&(_, callee)| writes(callee, at))
            })
            .max_by_key(|&function| index.callers(function).len())
            .ok_or_else(|| format!("what sets a box's {what} not found"))
    };
    Ok(Paint {
        background: painter(style.background, "background")?,
        border: painter(style.border_color, "border")?,
        surface: color(index, "background-mod-subtle")?,
        outline: color(index, "card-border-default")?,
        scrim: color(index, "background-scrim")?,
    })
}

/// What most of the themes that Discord comes with have for `name`.
pub(super) fn color(index: &Index, name: &str) -> Result<u32, String> {
    let key = format!("\"{name}\": \"#");
    let mut colors = BTreeMap::<u32, usize>::new();
    for at in index.text(key.as_bytes()) {
        let digits = index.image.read(at + key.len(), 8);
        let color = digits
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u32::from_str_radix(digits, 16).ok());
        if let Some(color) = color {
            *colors.entry(color).or_default() += 1;
        }
    }
    colors
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(color, _)| color)
        .ok_or_else(|| format!("no theme has {name}"))
}
