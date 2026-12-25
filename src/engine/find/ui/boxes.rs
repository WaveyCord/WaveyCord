//! Boxes, and what puts elements in them.
use super::types::DIV;
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Mnemonic, OpKind};
use std::collections::BTreeMap;

/// Everything the function at `function` calls, in the order of its code.
pub(super) fn called(index: &Index, function: usize) -> Vec<usize> {
    let calls = index.calls(function);
    calls.into_iter().map(|(_, callee)| callee).collect()
}

/// `Div::new`, `flex` and `flex_col`, which the row calls one after the other for
/// each of its columns, and the location it hands the first.
pub(super) fn columns(
    index: &Index,
    logs: usize,
    calls: &[(usize, usize)],
) -> Result<([usize; 3], usize), String> {
    let code = index.code(logs);
    let located = |from: usize, to: usize| {
        code.iter()
            .filter(|one| (from..to).contains(&(one.ip() as usize)))
            .filter(|one| one.is_ip_rel_memory_operand())
            .map(|one| one.ip_rel_memory_address() as usize)
            .find(|&at| index.location(at).is_some())
    };
    let mut seen = BTreeMap::<[usize; 3], (usize, usize)>::new();
    let mut from = logs;
    for three in calls.windows(3) {
        if let Some(location) = located(from, three[0].0) {
            seen.entry([three[0].1, three[1].1, three[2].1])
                .or_insert((0, location))
                .0 += 1;
        }
        from = three[0].0;
    }
    let found = seen
        .into_iter()
        .filter(|(_, (count, _))| *count >= 2)
        .map(|(columns, (_, location))| (columns, location))
        .collect();
    one(found, "the builders of a column")
}

/// What turns a `Div` into an element: mostly the next thing done with a row.
pub(super) fn into_any(index: &Index, action_row: usize) -> Result<usize, String> {
    let mut next = BTreeMap::<usize, usize>::new();
    for site in index.callers(action_row) {
        let calls = index.function(site).map(|own| index.calls(own.start));
        if let Some((_, callee)) = calls.into_iter().flatten().find(|(after, _)| *after > site) {
            *next.entry(callee).or_default() += 1;
        }
    }
    let most = next.values().copied().max().unwrap_or_default();
    let found = next.into_iter().filter(|(_, count)| *count == most);
    one(
        found.map(|(callee, _)| callee).collect(),
        "the builder of an element",
    )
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
