//! What decides who gets Discord's developer tools, and what opens them.
mod elements;
mod highlight;
mod panes;
mod pick;
mod recorder;
mod requests;
mod tabs;
mod window;

use crate::engine::{index::Index, one};

pub use elements::{Elements, SHARED, elements};
pub use highlight::{Highlight, NODE, highlight};
pub use panes::{CODE, Panes, SMALL, SMALL_BOLD, panes};
pub use pick::{Pick, pick};
pub use recorder::{STEPS, address, page, recorder};
pub use requests::{
    COLUMNS, MIDDLE, Matches, Requests, Sizes, Table, matches, requests, sizes, table,
};
pub use tabs::{Tabs, tabs};
pub use window::{Window, window};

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
