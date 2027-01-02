//! The notices over all of Discord's window, and what they are made with.
use super::window::refresh;
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Notices {
    /// `list(out, state, context) -> out`, a `Vec` of the notices there are, then whether
    /// there are any.
    pub list: usize,
    /// `new(out, about, look, text) -> out`, a banner.
    pub new: usize,
    /// `with_button(out, banner, button) -> out`.
    pub with_button: usize,
    /// Where a banner has what runs once it is closed. Without, it cannot be.
    pub close: usize,
    /// `wrap(out, name, length, banner) -> out`, an element of it.
    pub wrap: usize,
    pub refresh: usize,
}

pub fn find(index: &Index) -> Result<Notices, String> {
    let list = one(
        index.naming("shell-view/src/ui/frame_notices.rs"),
        "the notices over the window",
    )?;
    let named = index.naming("app-api/src/ui/frame_notices.rs");

    // A simple one has a text, a button, and can be closed.
    let simple = one(
        index.users(b"voice-last-session-notice"),
        "the notice of the last call",
    )?;
    let calls = index.calls(simple).into_iter().map(|call| call.1);
    let calls = calls.collect::<Vec<_>>();
    // Newer builds outline the helper that names `frame_notices.rs` out of `wrap`.
    let wrap = named
        .iter()
        .copied()
        .chain(named.iter().flat_map(|&function| {
            index
                .callers(function)
                .into_iter()
                .filter_map(|site| index.function(site).map(|range| range.start))
        }))
        .filter(|candidate| calls.contains(candidate))
        .max_by_key(|&function| index.callers(function).len())
        .ok_or("what makes a notice of a banner not found")?;
    let at = calls.iter().position(|&callee| callee == wrap);
    let before = at.and_then(|at| calls.get(at.checked_sub(4)?..at));
    let Some(&[new, with_button, closed, _]) = before else {
        return Err("the notice of the last call is made another way".into());
    };
    let often = |function: usize| index.callers(function).len() > 5;
    if !often(new) || !often(with_button) {
        return Err("the notice of the last call is made of something else".into());
    }
    about(index, new)?;
    Ok(Notices {
        list,
        new,
        with_button,
        close: close(&index.code(closed))?,
        wrap,
        refresh: refresh(index)?,
    })
}

/// What a banner is about only gives it a name: a text, and another that may be missing.
fn about(index: &Index, new: usize) -> Result<(), String> {
    let first = index.calls(new).first().map(|call| call.1);
    let first = first.ok_or("what names a banner not found")?;
    let missing = index.code(first).iter().any(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_kind() == OpKind::Memory
            && one.memory_displacement64() == ANOTHER as u64
            && one.try_immediate(1).is_ok_and(|none| none as u8 == 0xff)
    });
    missing
        .then_some(())
        .ok_or_else(|| "a banner is named another way".into())
}

/// Where what a banner is about has its name, and another one after that.
pub const NAME: usize = 0x10;
pub const ANOTHER: usize = 0x40;

/// It is put there as two words, one after the other, past all else that a banner has.
fn close(code: &[Instruction]) -> Result<usize, String> {
    let stores = code.iter().filter(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Register
            && one.memory_size().size() == 8
            && one.memory_base() != Register::RSP
    });
    let stores = stores.map(|one| one.memory_displacement64() as usize);
    let stores = stores.filter(|&at| at > 0xc0).collect::<BTreeSet<_>>();
    let both = stores.iter().filter(|at| stores.contains(&(*at + 8)));
    one(both.copied().collect(), "what runs once a notice is closed")
}
