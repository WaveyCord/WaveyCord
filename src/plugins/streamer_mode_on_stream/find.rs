//! Locates Discord's streamer mode setter and periodic tick function.
use crate::engine::{Query, index::Index, one};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct StreamerMode {
    /// `set_active(enabled, is_auto, cx)`.
    pub set_active: usize,
    /// `tick(cx) -> bool`.
    pub tick: usize,
}

/// Finds the streamer mode setter and the periodic tick function that receives `cx`.
pub fn find(index: &Index) -> Result<StreamerMode, String> {
    let query = Query::new(index);
    let analytics = query.unique_user(b"streamer_mode_toggle", "streamer mode analytics")?;
    let emit = find_emit(index, analytics)?;
    let setters = query.unique_callers(emit);
    let set_active = one(
        setters
            .iter()
            .copied()
            .filter(|&setter| {
                query
                    .distinct_callees(setter)
                    .into_iter()
                    .any(|callee| callee != setter && setters.contains(&callee))
            })
            .collect(),
        "streamer mode set_active",
    )?;
    let active_callers = query.unique_callers(set_active);
    let mut poll_matches = Vec::new();
    for function in index.naming("discord-desktop-platform/src/games.rs") {
        for (_, callee) in index.calls(function) {
            if active_callers.contains(&callee) {
                poll_matches.push((function, callee));
            }
        }
    }
    let (poll_fn, apply_auto) = one(poll_matches, "streamer mode poll and apply functions")?;
    let apply_callees: HashSet<usize> = query.distinct_callees(apply_auto).into_iter().collect();
    let tick_candidates = query
        .distinct_callees(poll_fn)
        .into_iter()
        .filter(|&callee| {
            callee != apply_auto
                && query.unique_callers(callee) == [poll_fn]
                && query
                    .distinct_callees(callee)
                    .into_iter()
                    .filter(|inner| apply_callees.contains(inner))
                    .count()
                    >= 3
        })
        .collect();
    let tick = one(tick_candidates, "streamer mode tick")?;
    Ok(StreamerMode { set_active, tick })
}

fn find_emit(index: &Index, analytics: usize) -> Result<usize, String> {
    let mut refs = Vec::new();
    for slot in index.words(analytics) {
        for back in (0..=0x40).step_by(8) {
            let Some(target) = slot.checked_sub(back) else {
                continue;
            };
            for site in index.references(target) {
                if let Some(function) = index.function(site) {
                    refs.push(function.start);
                }
            }
        }
    }
    one(refs, "streamer mode emitter")
}
