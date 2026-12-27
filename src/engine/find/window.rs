//! What has a window drawn anew.
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::Mnemonic;
use std::collections::BTreeSet;

/// `refresh(window, app)`, which has all of a window drawn once nothing is being drawn.
///
/// What marks an element for a debugger does so on a layer above the window. What adds a
/// layer and what takes one away again are given the window and the app last, and give just
/// these to what has the window drawn.
pub fn refresh(index: &Index) -> Result<usize, String> {
    let set = one(index.users(b"cdp-node-highlight"), "what marks an element")?;
    let mut found = BTreeSet::new();
    let layers = index.calls(set).into_iter().map(|call| call.1);
    for layer in layers.collect::<BTreeSet<_>>() {
        let calls = index.calls(layer);
        trace(&index.code(layer), |one, held| {
            let given = |last| {
                held.argument(0) == Some(Value::Argument(last - 1, 0))
                    && held.argument(1) == Some(Value::Argument(last, 0))
            };
            if one.mnemonic() == Mnemonic::Call && (3..6).any(given) {
                let callee = calls.iter().find(|call| call.0 == one.ip() as usize);
                found.extend(callee.map(|call| call.1));
            }
        });
    }
    one(found.into_iter().collect(), "what has a window drawn")
}
