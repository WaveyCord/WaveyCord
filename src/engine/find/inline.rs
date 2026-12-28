//! Mana's small parts that go among text: an icon on its own, and a button that is
//! only its label.
use super::ui::SCRATCH;
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Inline {
    /// `Icon::into_any(out, &mut icon, &Location) -> out`.
    pub icon_into_any: usize,
    /// `TextButton::new(out, id, length, &label) -> out`.
    pub link_new: usize,
    /// Where it keeps its handler, as a `Button` does, and a `u16` for the style of
    /// its text.
    pub link_click: usize,
    pub link_text: usize,
    /// `TextButton::into_any(out, &mut button, &Location) -> out`.
    pub link_into_any: usize,
    /// The style that muted text has.
    pub muted: u16,
}

/// How a text button starts: with which look it has, a `u32`. This one goes by the color
/// after it, as `0xRRGGBBAA`.
pub const EXACT: u32 = 5;

/// Mana's `Icon`, as what adds one to a box fills it in.
pub mod icon {
    /// Which it has of the ways to have an id: none, all bits set.
    pub const ID: usize = 0;
    /// Four optional colors, a `u32` that tells whether there is one and then the
    /// color as `0xRRGGBBAA`: for all of it, then for its layers.
    pub const COLORS: usize = 0x20;
    /// A `u32` out of Mana's sizes, or `CUSTOM`, whose `f32` of pixels follows.
    pub const SIZE: usize = 0x40;
    pub const CUSTOM: u32 = 6;
    /// Nothing to hand on, all bits set.
    pub const EXTRA: usize = 0x48;
    /// Two `f32`: how it is scaled and turned.
    pub const SCALE: usize = 0x68;
    /// Its `u16`, then whether it mirrors.
    pub const NAME: usize = 0x70;
    pub const MIRRORS: usize = 0x72;
}

pub fn find(index: &Index, styled: usize, muted: usize, title: u32) -> Result<Inline, String> {
    let icon_into_any = into_any(index, b"mana_gpui::components::icon::Icon")?;
    let link_into_any = into_any(index, b"mana_gpui::components::button::TextButton")?;
    if !filled(index, icon_into_any) {
        return Err("an icon is filled in differently".into());
    }
    let draws = index.naming("components/button.rs").into_iter();
    if !draws
        .into_iter()
        .any(|draw| exact(index, &index.code(draw)))
    {
        return Err("a text button's color is chosen differently".into());
    }
    let size = copied(&index.code(link_into_any)).ok_or("a text button's size not found")?;

    // A new one stores the style of its text along with its looks, whose last byte is
    // the third of them — either as one 64-bit write or as separate word/dword writes.
    let looks = u64::from(title) | 2 << 56;
    let starts = |code: &[Instruction]| {
        text_style(code, title, looks).is_some()
            && code.iter().any(|one| stores(one, Register::RSI))
            && code.iter().any(|one| stores(one, Register::RDX))
            && !code.iter().any(|one| one.mnemonic() == Mnemonic::Call)
    };
    let link_new = one(index.search(1..0x90, starts), "what makes a text button")?;
    let code = index.code(link_new);
    let link_text = text_style(&code, title, looks).ok_or("a text button's style not found")?;
    let empty: Vec<usize> = code
        .iter()
        .filter(|one| one.mnemonic() == Mnemonic::Mov && one.op0_kind() == OpKind::Memory)
        .map(|one| one.memory_displacement64() as usize)
        .filter(|&at| at != link_text)
        .collect();

    // Where one becomes an element, it was given a handler just before. Setters move all
    // of what they set.
    let mut clicks = Vec::new();
    for user in super::calling(index, link_into_any) {
        for (_, callee) in index.calls(user) {
            if index.function(callee).is_none_or(|own| own.len() > 0x140) {
                continue;
            }
            let code = index.code(callee);
            let at = (copied(&code) == Some(size))
                .then(|| super::ui::handler(index, &code))
                .flatten();
            clicks.extend(at.filter(|at| empty.contains(at)));
        }
    }
    let link_click = one(clicks, "a text button's handler")?;

    let mut style = None;
    trace(&index.code(muted), |one, held| {
        if index.callee(one) == Some(styled)
            && let Some(Value::Number(number)) = held.argument(1)
        {
            style = u16::try_from(number).ok();
        }
    });
    if link_click + 0x10 > SCRATCH || link_text + 8 > size as usize {
        return Err("a text button is larger than expected".into());
    }
    Ok(Inline {
        icon_into_any,
        link_new,
        link_click,
        link_text,
        link_into_any,
        muted: style.ok_or("the style of muted text not found")?,
    })
}

/// Whether `code` reads a look and a color, replaces the color by one of the theme's for
/// most looks, but goes past that for [`EXACT`].
fn exact(index: &Index, code: &[Instruction]) -> bool {
    /// How far the table of looks may be from where they are read.
    const NEAR: usize = 48;
    let loads = |one: &Instruction, at: u64| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register().is_gpr32()
            && one.op1_kind() == OpKind::Memory
            && one.memory_index() == Register::None
            && one.memory_displacement64() == at
    };
    code.windows(2).enumerate().any(|(at, two)| {
        if !loads(&two[0], 0) || !loads(&two[1], 4) || two[0].memory_base() != two[1].memory_base()
        {
            return false;
        }
        let color = two[1].op0_register();
        let near = &code[at + 2..code.len().min(at + NEAR)];
        let replaced = near
            .windows(2)
            .find(|two| two[0].op0_register() == color && two[0].memory_index() != Register::None);
        let Some(past) = replaced.map(|two| two[1].ip() as usize) else {
            return false;
        };
        let tables = near
            .iter()
            .filter(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand());
        tables.into_iter().any(|one| {
            let table = one.ip_rel_memory_address() as usize;
            let entry = index.image.read(table + EXACT as usize * 4, 4);
            let entry = entry.and_then(|entry| entry.try_into().ok());
            let to = entry.map(|entry| i32::from_le_bytes(entry) as isize);
            to.is_some_and(|to| table.wrapping_add_signed(to) == past)
        })
    })
}

/// What makes an element out of the component that is called `name`: of all that names
/// it, what the most places call.
fn into_any(index: &Index, name: &[u8]) -> Result<usize, String> {
    let users = index.users(name).into_iter();
    users
        .max_by_key(|&function| index.callers(function).len())
        .filter(|&function| index.callers(function).len() > 1)
        .ok_or_else(|| format!("{} not found", String::from_utf8_lossy(name)))
}

fn stores(one: &Instruction, register: Register) -> bool {
    register != Register::None
        && one.mnemonic() == Mnemonic::Mov
        && one.op0_kind() == OpKind::Memory
        && one.op1_kind() == OpKind::Register
        && one.op1_register() == register
}

/// Where `code` writes the default text style (`title`) followed 7 bytes later by `2`.
fn text_style(code: &[Instruction], title: u32, looks: u64) -> Option<usize> {
    let mut held = Register::None;
    for one in code {
        if one.op1_kind() == OpKind::Immediate64 && one.immediate64() == looks {
            held = one.op0_register();
        } else if stores(one, held) {
            return Some(one.memory_displacement64() as usize);
        }
    }
    code.iter().find_map(|one| {
        let at = one.memory_displacement64() as usize;
        let writes_title = one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_size().size() == 2
            && one.try_immediate(1).ok() == Some(u64::from(title));
        let writes_kind = writes_title
            && code.iter().any(|other| {
                other.mnemonic() == Mnemonic::Mov
                    && other.op0_kind() == OpKind::Memory
                    && other.memory_size().size() == 4
                    && other.memory_displacement64() as usize == at + 4
                    && other.try_immediate(1).ok() == Some(2 << 24)
            });
        writes_kind.then_some(at)
    })
}

/// How many bytes `code` first copies.
fn copied(code: &[Instruction]) -> Option<u32> {
    code.iter()
        .find(|one| one.op0_register() == Register::EDX && one.op1_kind() == OpKind::Immediate32)
        .map(|one| one.immediate32())
}

/// Whether a place that hands over an icon first fills it in as [`icon`] has it.
fn filled(index: &Index, into_any: usize) -> bool {
    // A box that takes an icon hands it to `into_any`; few places use either.
    let adds = super::calling(index, into_any)
        .into_iter()
        .filter(|&function| {
            index.function(function).is_some_and(|own| own.len() < 0x90)
                && index.callers(function).len() > 1
        });
    adds.flat_map(|add| index.callers(add)).any(|site| {
        let Some(own) = index.function(site) else {
            return false;
        };
        let code = index.code(own.start);
        let at = code.partition_point(|one| (one.ip() as usize) < site);
        let near = &code[at.saturating_sub(24)..at];
        let Some(start) = near.iter().rev().find_map(|one| {
            (one.mnemonic() == Mnemonic::Lea
                && one.op0_register() == Register::RDX
                && one.memory_base() == Register::RSP)
                .then(|| one.memory_displacement64())
        }) else {
            return false;
        };
        let sets = |at: usize, value: Option<u64>| {
            near.iter().any(|one| {
                one.op0_kind() == OpKind::Memory
                    && one.memory_base() == Register::RSP
                    && one.memory_displacement64() == start + at as u64
                    && match value {
                        Some(value) => {
                            one.op1_kind() != OpKind::Register
                                && one.immediate(1) & 0xff == value & 0xff
                        }
                        None => one.op1_kind() == OpKind::Register,
                    }
            })
        };
        sets(icon::ID, Some(u64::MAX))
            && sets(icon::COLORS, Some(1))
            && sets(icon::COLORS + 4, None)
            && (1..4).all(|layer| sets(icon::COLORS + layer * 8, Some(0)))
            && sets(icon::SIZE, Some(0))
            && sets(icon::EXTRA, Some(0xff))
            && sets(icon::SCALE, None)
            && sets(icon::NAME, None)
            && sets(icon::MIRRORS, Some(0))
    })
}
