//! Discord's dropdown, read off one of the short functions that show one: it makes
//! the dropdown, gives it its options, what is chosen and what a choice does, and
//! turns it into an element.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Select {
    /// `new(out, id, length) -> out`.
    pub new: usize,
    /// `option(out, &value, &label) -> out`, which takes both over: a `String`, then a
    /// `SharedString`.
    pub option: usize,
    pub option_size: usize,
    /// `options(out, select, &Vec<option>) -> out`, which takes both over.
    pub options: usize,
    /// `chosen(out, select, &Option<value>) -> out`, likewise.
    pub chosen: usize,
    /// Where it keeps its `Rc<dyn Fn(&value, &mut Window, &mut App)>`.
    pub handler: usize,
    /// `into_any(out, select) -> out`.
    pub into_any: usize,
    pub size: usize,
}

pub fn find(index: &Index) -> Result<Select, String> {
    let makers = index.naming("leyline/src/hosted/select.rs");
    // This one makes the id out of a name; the others are given one.
    let new = makers
        .iter()
        .copied()
        .filter(|&maker| {
            index.code(maker).iter().any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.op1_register() == Register::RSI
            })
        })
        .max_by_key(|&maker| index.callers(maker).len())
        .ok_or("what makes a dropdown not found")?;
    let mut errors = Vec::new();
    let mut users = index.naming("features_ui/checkout/payment_select.rs");
    if users.is_empty() {
        users = makers
            .iter()
            .flat_map(|&maker| super::calling(index, maker))
            .collect();
        users.sort_unstable();
        users.dedup();
    }
    for shows in users {
        match learn(index, shows, &makers, new) {
            Ok(select) => return Ok(select),
            Err(why) => errors.push(why),
        }
    }
    // The first is of what comes closest.
    let error = errors.into_iter().next();
    Err(error.unwrap_or_else(|| "nothing shows a dropdown".into()))
}

fn learn(index: &Index, shows: usize, makers: &[usize], new: usize) -> Result<Select, String> {
    let calls = index.calls(shows);
    let calls = calls.into_iter().map(|(_, callee)| callee);
    let calls = calls.collect::<Vec<_>>();
    let made = calls
        .iter()
        .position(|callee| makers.contains(callee))
        .ok_or("it makes no dropdown")?;
    let (before, after) = calls.split_at(made);

    // Options are made from texts by a loop that a callee of ours calls.
    let (option, option_size) = before
        .iter()
        .flat_map(|&callee| index.calls(callee))
        .find_map(|(_, each)| makes_options(index, each))
        .ok_or("what makes an option not found")?;
    let after = after[1..]
        .iter()
        .map(|&callee| (callee, index.code(callee)))
        .collect::<Vec<_>>();
    let options = after
        .iter()
        .find(|(_, code)| code.iter().any(|one| scales(one, option_size)))
        .ok_or("what gives a dropdown its options not found")?;
    let size = copied(&options.1).ok_or("how large a dropdown is not found")?;
    let builders = after.iter().filter(|(_, code)| copied(code) == Some(size));
    let handlers = builders
        .clone()
        .filter_map(|(callee, code)| Some((*callee, handler(index, code)?)))
        .collect::<Vec<_>>();
    let (gives, handler) = one(handlers, "what a choice does")?;
    // No text is a tag of its own, so it looks at that before it moves one in.
    let chosen = builders
        .filter(|(callee, code)| {
            *callee != gives
                && code.iter().any(|one| {
                    one.mnemonic() == Mnemonic::Cmp
                        && one.op0_register().size() == 1
                        && one.try_immediate(1).is_ok_and(|value| value & 0xFF == 0xFF)
                })
        })
        .map(|(callee, _)| *callee)
        .collect();
    // What we learn from shows its dropdown as the shop's choice of a currency, with that
    // for a label. The plain one names its own type.
    let into_any = index
        .users(b"leyline::hosted::select::Select")
        .into_iter()
        .filter(|&each| copied(&index.code(each)) == Some(size))
        // The element's own functions name it too, but nothing that makes one calls them.
        .filter(|&each| {
            super::calling(index, each).into_iter().any(|user| {
                let mut calls = index.calls(user).into_iter();
                calls.any(|(_, callee)| makers.contains(&callee))
            })
        })
        .collect();
    Ok(Select {
        new,
        option,
        option_size,
        options: options.0,
        chosen: one(chosen, "what sets a dropdown's choice")?,
        handler,
        into_any: one(into_any, "what turns a dropdown into an element")?,
        size,
    })
}

/// Whether `one` multiplies by `size`.
fn scales(one: &Instruction, size: usize) -> bool {
    one.mnemonic() == Mnemonic::Imul
        && one.op_count() == 3
        && one.try_immediate(2).is_ok_and(|by| by == size as u64)
}

/// How much `code` first has copied.
fn copied(code: &[Instruction]) -> Option<usize> {
    let copy = code.iter().find(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::EDX
            && one.op1_kind() == OpKind::Immediate32
    })?;
    Some(copy.immediate32() as usize)
}

/// What `each` makes an option with, right before it copies that into a list, and
/// how large one is.
fn makes_options(index: &Index, each: usize) -> Option<(usize, usize)> {
    let code = index.code(each);
    let size = copied(&code).filter(|size| (0x80..0x400).contains(size))?;
    code.iter().find(|one| scales(one, size))?;
    let copies = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::EDX
            && one.op1_kind() == OpKind::Immediate32
    })?;
    let option = code[..copies]
        .iter()
        .rev()
        .find_map(|one| index.callee(one))?;
    takes_string(&index.code(option)).then_some((option, size))
}

/// Whether `code` starts with reading where the text of its second argument is and how
/// long, as of a `String`. It frees that, so any other text would be freed wrongly.
fn takes_string(code: &[Instruction]) -> bool {
    let start = code
        .iter()
        .take_while(|one| one.mnemonic() != Mnemonic::Call);
    let reads = |at: u64, into: Register| {
        start.clone().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == into
                && one.op1_kind() == OpKind::Memory
                && one.memory_displacement64() == at
        })
    };
    reads(0x8, Register::RSI) && reads(0x10, Register::RDX)
}

/// Where `code` keeps a handler: its data, then the methods it has the address of.
fn handler(index: &Index, code: &[Instruction]) -> Option<usize> {
    const CALL: usize = 0x28;
    code.windows(2).find_map(|two| {
        let methods = two[0].mnemonic() == Mnemonic::Lea
            && two[0].is_ip_rel_memory_operand()
            && index
                .image
                .word(two[0].ip_rel_memory_address() as usize + CALL)
                .is_some_and(|call| index.image.is_code(call));
        let kept = two[1].mnemonic() == Mnemonic::Mov
            && two[1].op0_kind() == OpKind::Memory
            && two[1].op1_register() == two[0].op0_register()
            && two[1].memory_base() != Register::RSP;
        (methods && kept).then(|| two[1].memory_displacement64() as usize - 8)
    })
}
