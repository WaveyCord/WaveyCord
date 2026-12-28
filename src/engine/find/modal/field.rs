//! Text fields.
use super::{parts::most_used, types::Field};
use crate::engine::{
    find::calling,
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::BTreeMap;

pub(super) fn field(index: &Index) -> Result<Field, String> {
    const STATE: &[u8] = b"mana_gpui::components::rich_text::state::RichT";
    let into_any = most_used(
        index,
        index.users(b"leyline::hosted::text_input::TextInput"),
        "the text field",
    )?;
    // The state's own functions name its type. The one that sets the text first
    // gets what it was.
    let states = index.referrers(index.text(STATE));
    let mut pairs = Vec::new();
    for &set in &states {
        let mut reads = [false; 2];
        let mut reads_head = false;
        let mut drops = false;
        let mut get = None;
        trace(&index.code(set), |one, held| {
            if get.is_some() {
                return;
            }
            if let Some(callee) = index.callee(one) {
                if states.contains(&callee) {
                    let own = matches!(held.argument(0), Some(Value::Stack(_)))
                        && held.argument(1) == Some(Value::Argument(0, 0))
                        // The app, out of the context that comes third.
                        && held.argument(2) == Some(Value::Field(2, 0));
                    get = Some(own.then_some(callee));
                } else if held.argument(0) == Some(Value::Argument(1, 0)) {
                    // The `String` variant drops what it is given; we borrow.
                    drops = true;
                }
            } else if one.op1_kind() == OpKind::Memory {
                // Where a string starts, and its length; a `SharedString` also reads offset 0.
                reads_head |= held.place(one) == Some(Value::Argument(1, 0));
                reads[0] |= held.place(one) == Some(Value::Argument(1, 8));
                reads[1] |= held.place(one) == Some(Value::Argument(1, 0x10));
            }
        });
        if !drops
            && !reads_head
            && reads == [true; 2]
            && let Some(Some(get)) = get
        {
            pairs.push((set, get));
        }
    }
    let (set, get) = one(pairs, "what sets the text of a field")?;
    let mut entities = None;
    trace(&index.code(get), |one, held| {
        if entities.is_none()
            && index.callee(one).is_some()
            && let Some(Value::Argument(2, at @ 1..)) = held.argument(0)
        {
            entities = Some(at as usize);
        }
    });
    let entities = entities.ok_or("where the app has its entities not found")?;
    let map = index.naming("app/entity_map.rs");
    let short = |function: &usize| {
        index
            .function(*function)
            .is_some_and(|own| own.len() < 0x100)
    };
    let (new, input) = made(index, into_any)?;
    Ok(Field {
        new,
        input,
        into_any,
        get,
        set,
        state: most_used(
            index,
            map.iter().copied().filter(short),
            "what gives the state of an entity",
        )?,
        entities,
        update: most_used(
            index,
            map.iter().copied().filter(|function| !short(function)),
            "what updates an entity",
        )?,
        downgrade: most_used(
            index,
            index.search(0x20..0x48, |code| {
                counts(code, Register::RSI, Mnemonic::Inc)
            }),
            "what makes a weak entity",
        )?,
        drop_weak: most_used(
            index,
            index.search(0x18..0x3c, |code| {
                counts(code, Register::RDI, Mnemonic::Dec)
            }),
            "what drops a weak entity",
        )?,
        free_text: frees(index, &index.code(set)).ok_or("what frees a text not found")?,
    })
}

/// Whether `code` is all about the weak count of what `from` points to, which comes
/// second and is skipped if there is none.
pub(super) fn counts(code: &[Instruction], from: Register, change: Mnemonic) -> bool {
    let Some(at) = code.iter().position(|one| one.mnemonic() == change) else {
        return false;
    };
    let counter = code[at].memory_base();
    let read = code[..at].iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == counter
            && one.op1_kind() == OpKind::Memory
            && one.memory_base() == from
    });
    let skips = code[..at].iter().any(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_register() == counter
            && one.op1_kind() == OpKind::Immediate8to64
            && one.immediate8to64() == -1
    });
    // An entity's counts are in 0x50 bytes, which the last one frees.
    let frees = change == Mnemonic::Inc
        || code[at..].iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_register() == Register::ESI
                && one.op1_kind() == OpKind::Immediate32
                && one.immediate32() == 0x50
        });
    let first = code
        .iter()
        .find(|one| {
            !(one.mnemonic() == Mnemonic::Push && one.op0_register() == Register::RBP)
                && !(one.mnemonic() == Mnemonic::Mov
                    && one.op0_register() == Register::RBP
                    && one.op1_register() == Register::RSP)
        })
        .unwrap_or(&code[0]);
    code[at].has_lock_prefix()
        && code[at].memory_displacement64() == 8
        && read
        && skips
        && frees
        && (change == Mnemonic::Dec) == (first.op0_register() == Register::RDI)
}

/// What `code` calls when the count of a shared string, whose kind is 0x19, reaches
/// zero.
pub(super) fn frees(index: &Index, code: &[Instruction]) -> Option<usize> {
    let shared = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == 0x19
    })?;
    let count = shared
        + code[shared..]
            .iter()
            .take(6)
            .position(|one| one.mnemonic() == Mnemonic::Dec && one.has_lock_prefix())?;
    code[count..]
        .iter()
        .take(5)
        .find_map(|one| index.callee(one))
}

/// What makes the state of a plain field, and what makes a field of one, which
/// `into_any` turns into an element.
pub(super) fn made(index: &Index, into_any: usize) -> Result<(usize, usize), String> {
    // Fields made with a hint: they share what makes their state, which has
    // little other use.
    const HINTS: [&[u8]; 4] = [
        b"you@example.com",
        b"Search for a voice channel",
        b"Search for channels or friends",
        b"Enter your response...",
    ];
    let mut shared = BTreeMap::<usize, usize>::new();
    for hint in HINTS {
        let mut calls = index
            .referrers(index.text(hint))
            .into_iter()
            .filter(|&function| {
                index
                    .function(function)
                    .is_some_and(|own| (0x200..0x400).contains(&own.len()))
            })
            .flat_map(|function| index.calls(function))
            .map(|(_, callee)| callee)
            .collect::<Vec<_>>();
        calls.sort_unstable();
        calls.dedup();
        for callee in calls {
            *shared.entry(callee).or_default() += 1;
        }
    }
    let most = shared.values().copied().max().unwrap_or_default();
    let state = shared
        .into_iter()
        .filter(|&(_, count)| count == most && count > 1)
        .map(|(callee, _)| callee)
        .min_by_key(|&callee| index.callers(callee).len())
        .ok_or("what makes a field's state not found")?;
    // The least of what makes an entity of one sets nothing about it.
    let makers = calling(index, state)
        .into_iter()
        .filter(|&maker| {
            index
                .function(maker)
                .is_some_and(|own| own.len() > 0x200 && !index.callers(maker).is_empty())
        })
        .collect::<Vec<_>>();
    let least = makers
        .iter()
        .filter_map(|&maker| Some(index.function(maker)?.len()))
        .min();
    let new = most_used(
        index,
        makers
            .into_iter()
            .filter(|&maker| index.function(maker).map(|own| own.len()) == least),
        "what makes a plain field",
    )?;
    // What turns fields into elements was mostly given one just made, by a
    // function that fills in more of it than any other.
    let mut before = BTreeMap::<usize, usize>::new();
    for user in calling(index, into_any) {
        let mut calls = index
            .calls(user)
            .into_iter()
            .map(|(_, callee)| callee)
            .filter(|&callee| fills(index, callee))
            .collect::<Vec<_>>();
        calls.sort_unstable();
        calls.dedup();
        for callee in calls {
            *before.entry(callee).or_default() += 1;
        }
    }
    let input = before
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(callee, _)| callee)
        .ok_or("what makes a field not found")?;
    Ok((new, input))
}

/// Whether `function` shares the entity it is given, then fills in the parts of
/// what it makes.
pub(super) fn fills(index: &Index, function: usize) -> bool {
    const PARTS: usize = 24;
    if index
        .function(function)
        .is_none_or(|own| !(0xC0..0x200).contains(&own.len()))
    {
        return false;
    }
    let mut parts = 0;
    let mut first = None;
    trace(&index.code(function), |one, held| {
        if index.callee(one).is_some() {
            first.get_or_insert(held.argument(1) == Some(Value::Argument(1, 0)));
        }
        if one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && matches!(held.place(one), Some(Value::Argument(0, _)))
        {
            parts += 1;
        }
    });
    first == Some(true) && parts >= PARTS
}
