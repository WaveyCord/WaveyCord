//! What marks servers as read, on Discord's side too.
use super::calling;
use crate::engine::{index::Index, one};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Read {
    /// `mark(&mut servers, from: u8, account, account, app)`, with a `Vec` of ids that it
    /// takes over.
    pub mark: usize,
    /// `client(account, account, app) -> &client`, which most of Discord asks.
    pub client: usize,
}

pub fn find(index: &Index) -> Result<Read, String> {
    /// How many at least ask for the client of an account.
    const MANY: usize = 50;
    let own = |addr: usize| index.function(addr).map(|own| own.start);
    // The menus start a task that marks servers as read. A task is a box with a table,
    // whose first method after the usual three goes on with it.
    let menus = index.naming("nav/menus.rs");
    let menus = menus.into_iter().collect::<BTreeSet<_>>();
    let tasks = index.naming("ops/read_states.rs").into_iter();
    let tasks = tasks.filter(|task| menus.contains(task));
    let boxes = tasks
        .flat_map(|task| index.slots(task))
        .flat_map(|slot| index.references(slot - 0x18))
        .filter_map(own)
        .collect::<BTreeSet<_>>();
    let starts = boxes
        .into_iter()
        .flat_map(|boxed| calling(index, boxed))
        .flat_map(|spawn| calling(index, spawn))
        .collect::<BTreeSet<_>>();
    let found = starts.into_iter().filter_map(|mark| {
        let client = index.calls(mark).first()?.1;
        (index.callers(client).len() > MANY).then_some(Read { mark, client })
    });
    one(found.collect(), "what marks servers as read")
}
