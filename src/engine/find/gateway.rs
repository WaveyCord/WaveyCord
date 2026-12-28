//! The gateway: the observers Discord tells of each event, and the streams it
//! reads events from.
use super::{calling, names_source};
use crate::engine::{index::Index, one};
use iced_x86::{FlowControl, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

/// Where an observer's method table holds `on_dispatch`: after `drop`, `size`,
/// `align` and one method.
pub const ON_DISPATCH_SLOT: usize = 0x20;

/// What dispatching an event gives when nothing went wrong.
pub const DISPATCHED: i32 = -1;

#[derive(Serialize, Deserialize)]
pub struct Stream {
    pub poll_next: usize,
    /// The table entries that lead to it.
    pub slots: Vec<usize>,
}

#[derive(Serialize, Deserialize)]
pub struct Gateway {
    /// `register(client, observer, vtable)` of an observer of dispatches.
    pub register: usize,
    /// `dispatch(out, &client, &event, bool)` of an event's name and its data as JSON.
    pub dispatch: usize,
    pub streams: Vec<Stream>,
}

pub fn find(index: &Index) -> Result<Gateway, String> {
    Ok(Gateway {
        register: register(index)?,
        dispatch: dispatch(index)?,
        streams: streams(index)?,
    })
}

/// The function that is handed the method table of an observer whose
/// `on_dispatch` reads message events.
fn register(index: &Index) -> Result<usize, String> {
    let mut targets = Vec::new();
    for handler in index.users(b"MESSAGE_CREATE") {
        for slot in index.slots(handler) {
            for site in index.references(slot - ON_DISPATCH_SLOT) {
                targets.extend(table_receiver(index, site));
            }
        }
    }
    one(targets, "the dispatch observers' registration")
}

/// The function that has the stores read one event, then tells the observers of it and that
/// it was the last. The gateway's own does so with many, in the source of connections.
fn dispatch(index: &Index) -> Result<usize, String> {
    let ends = index.users(b"dispatch observer panicked at a batch end");
    let ends = one(ends, "the end of a batch of events")?;
    let mut whole = calling(index, ends);
    whole.retain(|&function| !names_source(index, function, "/src/client/connection.rs"));
    one(whole, "Discord's dispatcher")
}

/// What is called next with the table loaded at `site` as its third argument.
fn table_receiver(index: &Index, site: usize) -> Option<usize> {
    let code = index.code(site);
    let at = code.iter().position(|one| one.ip() as usize == site)?;
    let load = &code[at];
    if load.mnemonic() != Mnemonic::Lea || load.op0_register() != Register::RDX {
        return None;
    }
    let call = code[at + 1..].iter().take(10).find(|one| {
        matches!(
            one.flow_control(),
            FlowControl::Call
                | FlowControl::IndirectCall
                | FlowControl::UnconditionalBranch
                | FlowControl::IndirectBranch
        )
    })?;
    if call.op0_kind() == OpKind::NearBranch64 {
        Some(call.near_branch_target() as usize)
    } else if call.is_ip_rel_memory_operand() {
        index.image.word(call.ip_rel_memory_address() as usize)
    } else {
        None
    }
}

/// The `poll_next` of each gateway connection: it locks the socket's read half
/// and ends with a future that is ready at once, and is reached by table.
fn streams(index: &Index) -> Result<Vec<Stream>, String> {
    let locks = index
        .users(b"invalid unlocked state")
        .into_iter()
        .filter(|&function| names_source(index, function, "/src/lock/bilock.rs"))
        .collect::<Vec<_>>();
    let mut streams = locks
        .into_iter()
        .flat_map(|lock| calling(index, lock))
        .filter(|&function| names_source(index, function, "/src/future/ready.rs"))
        .map(|poll_next| Stream {
            poll_next,
            slots: index.slots(poll_next),
        })
        .filter(|stream| !stream.slots.is_empty())
        .collect::<Vec<_>>();
    streams.sort_unstable_by_key(|stream| stream.poll_next);
    streams.dedup_by_key(|stream| stream.poll_next);
    match streams.len() {
        1 | 2 => Ok(streams),
        0 => Err("the gateway streams not found".into()),
        count => Err(format!(
            "the gateway streams are ambiguous ({count} candidates)"
        )),
    }
}
