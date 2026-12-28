//! Context menus: what fills them, and what makes their items.
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// An item: its kind, whether its click is shared (0 is not), the click's box and
/// methods, then its props.
pub const ACTION: u64 = 2;
pub const CLICK: usize = 0x10;
pub const PROPS: usize = 0x20;
/// The kind of an item that is only a line.
pub const SEPARATOR: u64 = 4;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Items {
    /// An item's size.
    pub size: usize,
    /// `props(out, &label, u8, u8)`.
    pub props: usize,
    /// `with_id(out, item, id, length) -> out`.
    pub with_id: usize,
    /// `with_icon(out, item, icon: u16) -> out`.
    pub with_icon: usize,
    /// `with_color(out, item, color: u8) -> out`.
    pub with_color: usize,
    /// Makes room in a `Vec` of items for one more.
    pub grow: usize,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Menus {
    pub items: Items,
    /// `build(out, input, ..)` of a message's menu, and where `input` has its id.
    pub message: usize,
    pub message_id: usize,
    /// `build(out, id, ..)` of a channel's menu and of a group DM's.
    pub targets: [usize; 2],
    /// `build(out, id, ..)` of a DM's menu, by the DM's channel, which gives its items.
    pub dm: usize,
    /// `rows(out, &mut items, ..)`, which both hand their items to.
    pub rows: usize,
}

pub fn find(index: &Index) -> Result<Menus, String> {
    // The other user of this name only shows the menu.
    let message = index
        .referrers(index.text(b"MessageContextMenumessage_context_menu"))
        .into_iter()
        .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
        .ok_or("a message's menu not found")?;
    let (with_icon, size) = setter(index, message, Register::DX)?;
    let [channel, group] = ["/channel_menu.rs", "/group_dm.rs"].map(|file| {
        let mut found = index.naming(file);
        // The one that fills the menu makes room for item after item.
        found.sort_by_key(|&function| {
            std::cmp::Reverse(index.function(function).map(|own| own.len()))
        });
        found
    });
    let grow = index
        .search(1..0x40, |code| grows(code, size))
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("what makes room for a menu item not found")?;
    let rows = index.search(0x100..0x600, |code| copies(code, size));
    let filled = |functions: &[usize]| {
        functions.iter().find_map(|&build| {
            let calls = index.calls(build);
            if !calls.iter().any(|&(_, callee)| callee == grow) {
                return None;
            }
            // By way of a function that also shows the menu.
            let step = calls.iter().rev().find_map(|&(_, callee)| {
                let inner = index.calls(callee).into_iter().map(|(_, callee)| callee);
                inner.chain([callee]).find(|step| rows.contains(step))
            })?;
            Some((build, step))
        })
    };
    let (channel, rows_of_channel) = filled(&channel).ok_or("a channel's menu not found")?;
    let (group, rows_of_group) = filled(&group).ok_or("a group's menu not found")?;
    if rows_of_channel != rows_of_group {
        return Err("menus of channels and groups end differently".into());
    }
    // What takes the items of this one goes through them itself.
    let mut direct: Vec<_> = index
        .naming("/dm_menu.rs")
        .into_iter()
        .filter(|&build| index.calls(build).iter().any(|call| call.1 == grow))
        .collect();
    if direct.len() > 1 {
        let walks = |function: usize| {
            index.code(function).iter().any(|one| {
                one.mnemonic() == Mnemonic::Imul
                    && one.op_count() == 3
                    && one.try_immediate(2).is_ok_and(|by| by == size as u64)
            })
        };
        direct.retain(|&build| {
            super::calling(index, build).into_iter().any(|caller| {
                let calls = index.calls(caller);
                let mut pairs = calls.windows(2);
                pairs.any(|two| two[0].1 == build && walks(two[1].1))
            })
        });
    }
    let dm = one(direct, "a DM's menu")?;
    Ok(Menus {
        items: Items {
            size,
            props: props(index, size)?,
            with_id: with_id(index, message, size)?,
            with_icon,
            with_color: setter(index, channel, Register::DL)?.0,
            grow,
        },
        message,
        message_id: message_id(index, message)?,
        targets: [channel, group],
        dm,
        rows: rows_of_channel,
    })
}

/// The number that `code` puts in `register` last, before `end`.
fn number(code: &[Instruction], register: Register) -> Option<usize> {
    code.iter()
        .rev()
        .find(|one| one.op_count() > 1 && one.op0_register() == register)
        .filter(|one| one.mnemonic() == Mnemonic::Mov && one.op1_kind() == OpKind::Immediate32)
        .map(|one| one.immediate32() as usize)
}

/// What `menu` calls to set the part of an item that fits `register`, its third
/// argument, whatever the kind of item; and the size of the item it then moves.
fn setter(index: &Index, menu: usize, register: Register) -> Result<(usize, usize), String> {
    let mut found = Vec::new();
    trace(&index.code(menu), |one, held| {
        let Some(callee) = index.callee(one) else {
            return;
        };
        if index.function(callee).is_none_or(|own| own.len() > 0x80) {
            return;
        }
        // Of what is one byte, only the color of what cannot be undone is 2.
        if register == Register::DL && held.argument(2) != Some(Value::Number(2)) {
            return;
        }
        let code = index.code(callee);
        let sets = code.iter().position(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.op1_register() == register
                && one.memory_base() == Register::RSI
                && one.memory_index() != Register::None
        });
        let moves = sets.and_then(|sets| number(&code[sets..], Register::EDX));
        if let Some(size) = moves {
            found.push((callee, size));
        }
    });
    most(found).ok_or_else(|| "what sets a part of a menu item not found".into())
}

/// What `found` has more often than anything else. Some items have a second icon, but
/// more have the first.
fn most<T: Ord>(mut found: Vec<T>) -> Option<T> {
    found.sort_unstable();
    let mut counts = Vec::<(usize, T)>::new();
    for one in found {
        match counts.last_mut() {
            Some((count, last)) if *last == one => *count += 1,
            _ => counts.push((1, one)),
        }
    }
    counts.sort_by_key(|&(count, _)| count);
    let (count, last) = counts.pop()?;
    let tied = counts.last().is_some_and(|&(other, _)| other == count);
    (!tied).then_some(last)
}

/// What `menu` names its items with: given an id and its length, it moves an item.
fn with_id(index: &Index, menu: usize, size: usize) -> Result<usize, String> {
    let mut named = BTreeMap::<usize, usize>::new();
    trace(&index.code(menu), |one, held| {
        if let Some(callee) = index.callee(one)
            && matches!(held.argument(0), Some(Value::Stack(_)))
            && matches!(held.argument(1), Some(Value::Stack(_)))
            && matches!(held.argument(2), Some(Value::Address(_)))
            && matches!(held.argument(3), Some(Value::Number(1..64)))
        {
            *named.entry(callee).or_default() += 1;
        }
    });
    named
        .into_iter()
        .filter(|&(callee, _)| {
            index.code(callee).iter().any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_register() == Register::EDX
                    && one.op1_kind() == OpKind::Immediate32
                    && one.immediate32() as usize == size
            })
        })
        .max_by_key(|&(_, count)| count)
        .map(|(callee, _)| callee)
        .ok_or_else(|| "what names a menu item not found".into())
}

/// What makes an item's props: the first thing done by what puts together an item
/// with a click of its own, which also shows how items are laid out.
fn props(index: &Index, size: usize) -> Result<usize, String> {
    let sets = |code: &[Instruction], at: usize, value: u64| {
        code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.op1_kind() == OpKind::Immediate32to64
                && one.memory_displacement64() as usize == at
                && one.memory_base() != Register::RSP
                && one.immediate32to64() as u64 == value
        })
    };
    let makers = index.search(0x40..0x180, |code| {
        let copied = code.windows(3).any(|three| {
            three[0].mnemonic() == Mnemonic::Lea
                && three[0].op0_register() == Register::RDI
                && three[0].memory_displacement64() as usize == PROPS
                && number(three, Register::EDX).is_some_and(|props| {
                    // They are its last part, up to what aligns it.
                    (1..=size).contains(&(PROPS + props)) && size - (PROPS + props) < 0x20
                })
        });
        copied && sets(code, 0, ACTION) && sets(code, 8, 0)
    });
    let mut used = BTreeMap::<usize, usize>::new();
    for maker in makers {
        if let Some(&(_, first)) = index.calls(maker).first() {
            *used.entry(first).or_default() += 1;
        }
    }
    used.into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(first, _)| first)
        .ok_or_else(|| "what makes a menu item's props not found".into())
}

/// Whether `code` makes room for one more item of `size` bytes.
fn grows(code: &[Instruction], size: usize) -> bool {
    let first = code.iter().position(|one| {
        matches!(
            one.flow_control(),
            FlowControl::Call | FlowControl::IndirectCall
        )
    });
    let before = &code[..first.unwrap_or(0)];
    number(before, Register::R8D) == Some(size)
        && number(before, Register::EDX) == Some(1)
        && number(before, Register::ECX) == Some(8)
}

/// Whether `code` starts by making room for as many items as its second argument
/// has.
fn copies(code: &[Instruction], size: usize) -> bool {
    let first = code.iter().position(|one| {
        matches!(
            one.flow_control(),
            FlowControl::Call | FlowControl::IndirectCall
        )
    });
    let before = &code[..first.unwrap_or(0).min(24)];
    number(before, Register::R8D) == Some(size)
        && number(before, Register::ECX) == Some(8)
        && before.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op1_kind() == OpKind::Memory
                && one.memory_base() == Register::RSI
                && one.memory_displacement64() == 0x10
        })
}

/// Where the input of `menu` has the message's id: it reads that, then the
/// channel's right before it, ahead of anything it shows.
fn message_id(index: &Index, menu: usize) -> Result<usize, String> {
    let mut read = Vec::new();
    trace(&index.code(menu), |one, held| {
        if one.mnemonic() == Mnemonic::Mov
            && one.op1_kind() == OpKind::Memory
            && one.op0_register().size() == 8
            && let Some(Value::Argument(1, at @ 0..)) = held.place(one)
        {
            read.push(at as usize);
        }
    });
    read.windows(2)
        .find(|two| two[0] == two[1] + 8)
        .map(|two| two[0])
        .ok_or_else(|| "the message of a menu not found".into())
}

#[cfg(test)]
mod tests {
    use super::most;

    #[test]
    fn what_is_there_most_often_must_be_alone_in_that() {
        assert_eq!(most(vec![2, 7, 2, 7, 2]), Some(2));
        assert_eq!(most(vec![2, 7]), None);
        assert_eq!(most(Vec::<u8>::new()), None);
    }
}
