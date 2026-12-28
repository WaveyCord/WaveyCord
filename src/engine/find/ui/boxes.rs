//! Boxes, and what puts elements in them.
use super::types::DIV;
use crate::engine::{
    find::calling,
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Mnemonic, OpKind};

pub(super) struct Columns {
    /// `Div::new`, `flex` and `flex_col`.
    pub(super) builders: [usize; 3],
    /// A place in Discord's source, as the first is given.
    pub(super) caller: usize,
    /// What turns a `Div` into an element.
    pub(super) into_any: usize,
}

/// The builders that `forms` start a column with, one after the other. The last two are
/// copies of the same function but for what they write. What gives a column away as an
/// element is a mere jump.
pub(super) fn columns(index: &Index, forms: &[usize]) -> Result<Columns, String> {
    /// A jump by way of a table.
    const JUMP: usize = 0x10;
    let size = |function: usize| index.function(function).map_or(0, |own| own.len());
    let scan = |only_first: bool| {
        let mut builders = Vec::new();
        let mut callers = Vec::new();
        let mut given = Vec::new();
        for &form in forms {
            let code = index.code(form);
            let calls = index.calls(form);
            let limit = if only_first {
                calls.len().min(3)
            } else {
                calls.len()
            };
            let mut matched = false;
            for window in calls[..limit].windows(3) {
                let [new, flex, col] = [window[0], window[1], window[2]];
                if flex.1 == col.1 || size(flex.1) != size(col.1) || size(new.1) <= size(flex.1) {
                    continue;
                }
                let at = code.partition_point(|one| (one.ip() as usize) < new.0);
                let start = if only_first { 0 } else { at.saturating_sub(8) };
                let caller = code[start..at]
                    .iter()
                    .filter(|one| one.is_ip_rel_memory_operand())
                    .map(|one| one.ip_rel_memory_address() as usize)
                    .find(|&at| index.location(at).is_some());
                let Some(caller) = caller else { continue };
                builders.push([new.1, flex.1, col.1]);
                callers.push(caller);
                matched = true;
            }
            if matched {
                trace(&code, |one, held| {
                    if held.argument(0) == Some(Value::Argument(0, 0))
                        && matches!(held.argument(1), Some(Value::Stack(_)))
                        && let Some(callee) = index.callee(one)
                        && (1..=JUMP).contains(&size(callee))
                    {
                        given.push(callee);
                    }
                });
            }
        }
        (builders, callers, given)
    };
    let (mut builders, mut callers, mut given) = scan(true);
    if builders.is_empty() {
        (builders, callers, given) = scan(false);
        if builders.len() > 1 {
            let mut counts = std::collections::BTreeMap::<[usize; 3], usize>::new();
            for &triple in &builders {
                *counts.entry(triple).or_default() += 1;
            }
            let best = counts.values().copied().max().unwrap_or(0);
            if best > 1 {
                builders.retain(|triple| counts[triple] == best);
            }
        }
    }
    Ok(Columns {
        builders: one(builders, "the builders of a column")?,
        caller: callers.first().copied().ok_or("a column has no place")?,
        into_any: one(given, "the builder of an element")?,
    })
}

/// What adds a box to a box: it turns the second into an element as `into_any` does, then
/// hands it to the first.
pub(super) fn child(index: &Index, into_any: usize) -> Result<usize, String> {
    const SMALL: usize = 0x90;
    let &(_, boxes) = index
        .calls(into_any)
        .first()
        .ok_or("the builder of an element boxes nothing")?;
    calling(index, boxes)
        .into_iter()
        .filter(|&function| {
            index
                .function(function)
                .is_some_and(|own| own.len() < SMALL)
                && push(index, function).is_ok()
        })
        .max_by_key(|&function| index.callers(function).len())
        .ok_or_else(|| "what adds a box to a box not found".into())
}

/// How many bytes `function` writes to its argument `out`, looking into what it
/// calls `depth` deep.
pub(super) fn written(index: &Index, function: usize, out: usize, depth: usize) -> usize {
    let mut extent = 0;
    let mut deeper = Vec::new();
    trace(&index.code(function), |one, held| {
        let within = |value| match value {
            Some(Value::Argument(number, at)) if number == out => usize::try_from(at).ok(),
            _ => None,
        };
        if matches!(
            one.flow_control(),
            FlowControl::Call | FlowControl::IndirectCall
        ) {
            if let Some(at) = within(held.argument(0))
                && let Some(Value::Number(length)) = held.argument(2)
            {
                // A copy of that many bytes.
                extent = extent.max(at + length as usize);
            } else if depth > 0
                && let Some(callee) = index.callee(one)
            {
                for number in 0..6 {
                    if let Some(at) = within(held.argument(number)) {
                        deeper.push((callee, number, at));
                    }
                }
            }
        } else if one.op_count() > 0
            && one.op0_kind() == OpKind::Memory
            && one.mnemonic() != Mnemonic::Cmp
            && let Some(at) = within(held.place(one))
        {
            extent = extent.max(at + one.memory_size().size());
        }
    });
    for (callee, number, at) in deeper {
        let inner = written(index, callee, number, depth - 1);
        if inner > 0 {
            extent = extent.max(at + inner);
        }
    }
    extent
}

/// What `Div::child` hands the parent's children first, and where they are.
pub(super) fn push(index: &Index, child: usize) -> Result<(usize, usize), String> {
    let mut found = Vec::new();
    trace(&index.code(child), |one, held| {
        if let Some(Value::Argument(1, at @ 1..)) = held.argument(0)
            && let Some(callee) = index.callee(one)
            && one.flow_control() != FlowControl::UnconditionalBranch
            && at as usize + 24 <= DIV
        {
            found.push((callee, at as usize));
        }
    });
    one(found, "the function that adds a child")
}
