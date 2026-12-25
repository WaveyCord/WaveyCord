//! Buttons and switches.
use super::types::{COLORS, Controls, Looks, SCRATCH};
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

/// Where `code` keeps a handler: `on_click` stores the boxed one, then the address of
/// its methods.
pub(in crate::engine::find) fn handler(index: &Index, code: &[Instruction]) -> Option<usize> {
    /// Where a handler's method table holds its call: past drop, size, align and
    /// the two other ways to call it.
    const CALL: usize = 0x28;
    code.windows(2).find_map(|two| {
        let methods = two[0].is_ip_rel_memory_operand()
            && two[0].mnemonic() == Mnemonic::Lea
            && index
                .image
                .word(two[0].ip_rel_memory_address() as usize + CALL)
                .is_some_and(|call| index.image.is_code(call));
        let stored = two[1].mnemonic() == Mnemonic::Mov
            && two[1].op0_kind() == OpKind::Memory
            && two[1].op1_kind() == OpKind::Register
            && two[1].op1_register() == two[0].op0_register();
        (methods && stored)
            .then(|| two[1].memory_displacement64() as usize)
            .and_then(|at| at.checked_sub(8))
            .filter(|&at| at > 0 && at < SCRATCH)
    })
}

/// The button is made right after its label is loaded, then set up by `setters`.
pub(super) fn controls(
    index: &Index,
    setters: &[usize],
    action_row: usize,
    child_div: usize,
) -> Result<Controls, String> {
    const SWITCH: &[u8] = b"mana_gpui::components::switch::SwitchIndicator";
    let (&button_new, setters) = setters.split_first().ok_or("the row has no button")?;
    let on_click = setters
        .iter()
        .find_map(|&callee| handler(index, &index.code(callee)))
        .ok_or("nothing sets the button's handler")?;
    // A new button has none, so ours replaces nothing.
    let empty = index.code(button_new).iter().any(|one| {
        one.op_count() > 0
            && one.op0_kind() == OpKind::Memory
            && one.memory_displacement64() as usize == on_click
    });
    if !empty {
        return Err("a new button's handler is elsewhere".into());
    }
    let switch_into_any = index
        .users(SWITCH)
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("the switch not found")?;
    // Last, the row adds its button to a second column, and that to itself.
    let mut child = Vec::new();
    let mut last = None;
    trace(&index.code(action_row), |one, held| {
        let Some(callee) = index.callee(one) else {
            return;
        };
        let stack = |number| matches!(held.argument(number), Some(Value::Stack(_)));
        if callee == child_div && held.argument(0) == Some(Value::Argument(0, 0)) {
            child.extend(last);
        }
        last = (callee != child_div && (0..3).all(stack)).then_some(callee);
    });
    Ok(Controls {
        button_new,
        on_click,
        child: one(child, "what adds a button to a box")?,
        switch_into_any,
        looks: looks(index, button_new),
    })
}

/// Reads where a button keeps its looks off what `button_new` writes: no icon, that
/// it is not only one, the first style, and the largest size.
pub(super) fn looks(index: &Index, button_new: usize) -> Option<Looks> {
    const LARGEST: u64 = 2;
    let mut held = BTreeMap::<Register, u64>::new();
    let mut stores = Vec::new();
    for one in index.code(button_new) {
        if one.op_count() != 2 {
            continue;
        }
        let value = match one.op1_kind() {
            _ if one.mnemonic() == Mnemonic::Xor && one.op0_register() == one.op1_register() => {
                Some(0)
            }
            OpKind::Register => held.get(&one.op1_register().full_register()).copied(),
            OpKind::Memory => None,
            _ => one.try_immediate(1).ok(),
        };
        if one.op0_kind() == OpKind::Register {
            let to = one.op0_register().full_register();
            match value {
                Some(value) => held.insert(to, value),
                None => held.remove(&to),
            };
        } else if one.op0_kind() == OpKind::Memory
            && one.mnemonic() == Mnemonic::Mov
            && let Some(value) = value
        {
            let size = one.memory_size().size();
            let mask = u64::MAX >> (64 - 8 * size);
            stores.push((one.memory_displacement64() as usize, size, value & mask));
        }
    }
    let (icon, style, size) = stores.windows(4).find_map(|four| match *four {
        [
            (icon, 2, 0xFFFF),
            (only, 1, 0),
            (style, 1, 0),
            (size, 1, LARGEST),
        ] if only == icon + 2 => Some((icon, style, size)),
        _ => None,
    })?;
    // Each kind of color is a flag, then room for three: nothing writes there.
    let flag = |at: usize| stores.contains(&(at, 4, 0));
    let empty = |at: usize| {
        !stores
            .iter()
            .any(|(store, ..)| (at + 4..at + COLORS).contains(store))
    };
    let background = stores
        .iter()
        .map(|&(at, ..)| at)
        .filter(|&at| (0..3).all(|kind| flag(at + kind * COLORS) && empty(at + kind * COLORS)))
        .min()?;
    // Two sizes are left open like this. The icon's is the later one.
    let icon_size = stores
        .iter()
        .filter(|&&(at, size, value)| size == 4 && value == 0xFFFF_FFFF && at > background)
        .map(|&(at, ..)| at)
        .max()?;
    // One with only an icon starts as any other, then has its icon put in.
    const SMALL: usize = 0x600;
    let puts_icon = |function: usize| {
        if index.function(function).is_none_or(|own| own.len() > SMALL) {
            return false;
        }
        let code = index.code(function);
        code.windows(2).any(|two| {
            let to = |one: &Instruction, at: usize, size: usize| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.memory_displacement64() as usize == at
                    && one.memory_size().size() == size
            };
            to(&two[0], icon, 2)
                && two[0].op1_kind() == OpKind::Register
                && to(&two[1], icon + 2, 1)
                && two[1].try_immediate(1).ok() == Some(1)
        }) && code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op1_register() == Register::ECX
                && one.op0_kind() == OpKind::Register
        })
    };
    let mut makers = crate::engine::find::calling(index, button_new);
    makers.retain(|&function| puts_icon(function));
    // There may be a copy for each crate that uses it.
    let icon_new = makers
        .into_iter()
        .max_by_key(|&function| index.callers(function).len())?;
    Some(Looks {
        icon_new,
        style,
        size,
        background,
        icon_size,
    })
}
