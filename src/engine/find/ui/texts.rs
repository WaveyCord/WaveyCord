//! Texts in Discord's styles.
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::FlowControl;
use std::collections::BTreeMap;

/// The first call of `function`, if it makes a text: `text(out, style, &string, place)`.
fn first(index: &Index, function: usize) -> Option<(usize, u32)> {
    let mut seen = false;
    let mut found = None;
    trace(&index.code(function), |one, held| {
        let Some(callee) = index.callee(one) else {
            return;
        };
        if std::mem::replace(&mut seen, true)
            || one.flow_control() == FlowControl::UnconditionalBranch
        {
            return;
        }
        if let (Some(Value::Number(style)), Some(Value::Address(place))) =
            (held.argument(1), held.argument(3))
            && index.location(place).is_some()
        {
            found = u32::try_from(style).ok().map(|style| (callee, style));
        }
    });
    found
}

/// What makes a text in one of Discord's styles, by its number: most of the small functions
/// of `forms` start with it. A few use the one for nodes.
pub(super) fn styled(index: &Index, forms: &[usize]) -> Result<usize, String> {
    const SMALL: usize = 0x120;
    let mut votes = BTreeMap::<usize, usize>::new();
    for &form in forms {
        if index.function(form).is_some_and(|own| own.len() < SMALL)
            && let Some((callee, _)) = first(index, form)
        {
            *votes.entry(callee).or_default() += 1;
        }
    }
    let most = votes.values().copied().max().unwrap_or_default();
    let found = votes.into_iter().filter(|(_, count)| *count == most);
    one(
        found.map(|(callee, _)| callee).collect(),
        "what makes a text",
    )
}

/// The one of `texts` that makes a text by way of `styled` and does no more than color it.
/// Its style has to be the one known for descriptions, as titles go by a known number too.
pub(super) fn muted(
    index: &Index,
    texts: &[usize],
    styled: usize,
    description: u32,
) -> Result<usize, String> {
    const SMALL: usize = 0x80;
    let found = texts.iter().copied().filter(|&text| {
        index.function(text).is_some_and(|own| own.len() < SMALL)
            && first(index, text) == Some((styled, description))
    });
    one(found.collect(), "what makes a description")
}

/// What is mostly done with what `function` makes, right after.
pub(super) fn follows(index: &Index, function: usize) -> Option<usize> {
    let mut next = BTreeMap::<usize, usize>::new();
    for site in index.callers(function) {
        let calls = index.function(site).map(|own| index.calls(own.start));
        let after = calls.into_iter().flatten().find(|(at, _)| *at > site);
        if let Some((_, callee)) = after {
            *next.entry(callee).or_default() += 1;
        }
    }
    let most = next.into_iter().max_by_key(|(_, count)| *count);
    most.map(|(callee, _)| callee)
}
