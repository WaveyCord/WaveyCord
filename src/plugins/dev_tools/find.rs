//! What decides who gets Discord's developer tools, and what opens them.
use crate::engine::{index::Index, one};

/// `allowed(accounts, app) -> bool`.
pub fn find(index: &Index) -> Result<usize, String> {
    let kept = one(
        index.users(b"DISCORD_DESKTOP_DEVTOOLS_OPEN"),
        "how the developer tools were left",
    )?;
    // Whether they show is whether they are allowed, then whether they were left open.
    let shown = index.callers(kept).into_iter().filter_map(|site| {
        let function = index.function(site)?;
        let calls = index.calls(function.start);
        let calls = calls.iter().map(|&(_, callee)| callee).collect::<Vec<_>>();
        match calls[..] {
            [allowed, second, _] if second == kept && function.len() < 0x40 => Some(allowed),
            _ => None,
        }
    });
    one(shown.collect(), "who may use the developer tools")
}

/// What the network recorder is made of.
pub const STEPS: usize = 7;

/// Where each step of the network recorder asks `staff(client) -> bool`. Much else asks
/// the same, and is none of ours.
pub fn recorder(index: &Index) -> Result<[usize; STEPS], String> {
    let steps = index.users(b"network capture runs only for ");
    let first = |step: &usize| index.calls(*step).first().copied();
    let calls = steps.iter().filter_map(first).collect::<Vec<_>>();
    // The first thing that all but the reading of a finished recording do.
    let asked = calls
        .iter()
        .map(|&(_, callee)| callee)
        .max_by_key(|callee| {
            let same = calls.iter().filter(|(_, other)| other == callee);
            same.count()
        });
    let staff = asked.ok_or("the network recorder not found")?;
    let sites = steps
        .iter()
        .map(|&step| {
            let asks = index.calls(step).into_iter();
            let asks = asks.filter(|&(_, callee)| callee == staff);
            one(
                asks.map(|(site, _)| site).collect(),
                "a check of the network recorder",
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let count = sites.len();
    let changed = |_| format!("the network recorder has {count} steps");
    sites.try_into().map_err(changed)
}
