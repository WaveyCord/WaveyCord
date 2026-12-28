//! What decides on a link that is clicked: open it, or warn about it first.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Links {
    /// `judge(out, &state, url, length, flag) -> out`, a verdict that opens with its
    /// kind, then has the link.
    pub judge: usize,
    /// The kind of a link to open, and of one that is not trusted.
    pub open: u64,
    pub untrusted: u64,
    /// Where an untrusted one has the name it is shown by, a `String`, and whether it
    /// is for an app rather than the web.
    pub shown: usize,
    pub app: usize,
    /// `download(out, url, length) -> out`, what a link downloads that may be
    /// harmful, or [`NOTHING`].
    pub download: usize,
}

/// How an `Option` without anything opens.
pub const NOTHING: u64 = u64::MAX;

pub fn find(index: &Index) -> Result<Links, String> {
    let downloads = index.referrers(index.text(b"archive/refs/"));
    let mut found = Vec::new();
    for function in index.naming("ops-chat/src/masked_links.rs") {
        let calls = index.calls(function);
        let callees = calls.iter().map(|&(_, callee)| callee);
        let Some(download) = { callees }.find(|callee| downloads.contains(callee)) else {
            continue;
        };
        if let Some((untrusted, shown, app)) = warning(&index.code(function)) {
            found.push((function, download, untrusted, shown, app));
        }
    }
    let (decides, download, untrusted, shown, app) = one(found, "what judges links")?;
    // Opening is what most ways through it come to.
    let mut kinds = BTreeMap::<u64, usize>::new();
    for one in index.code(decides) {
        if one.mnemonic() == Mnemonic::Mov && one.op1_kind() == OpKind::Immediate32 {
            let kind = u64::from(one.immediate32());
            if one.op0_kind() == OpKind::Register && kind.abs_diff(untrusted) < 8 {
                *kinds.entry(kind).or_default() += 1;
            }
        }
    }
    let open = kinds
        .iter()
        .max_by_key(|&(_, count)| count)
        .filter(|&(kind, count)| *count > 2 && *kind != untrusted)
        .map(|(&kind, _)| kind)
        .ok_or("the verdict to open a link not found")?;
    if !gives_nothing(&index.code(download)) {
        return Err("what a link downloads is told differently".into());
    }
    // This hands on what it is given but for more of its own.
    let callers = index.callers(decides).into_iter();
    let callers = callers.filter_map(|site| Some(index.function(site)?.start));
    Ok(Links {
        judge: one(callers.collect(), "what has links judged")?,
        open,
        untrusted,
        shown,
        app,
        download,
    })
}

/// The kind of verdict that `code` gives with a flag, and where that has its second
/// `String` and the flag.
fn warning(code: &[Instruction]) -> Option<(u64, usize, usize)> {
    let mut found = Vec::new();
    for (at, one) in code.iter().enumerate() {
        let base = one.memory_base();
        if one.mnemonic() != Mnemonic::Mov
            || one.op0_kind() != OpKind::Memory
            || one.op1_kind() != OpKind::Immediate32to64
            || one.memory_displacement64() != 0
            || base == Register::RSP
        {
            continue;
        }
        let stores = code[at.saturating_sub(12)..at]
            .iter()
            .filter(|one| one.op0_kind() == OpKind::Memory && one.memory_base() == base)
            .map(|one| {
                (
                    one.memory_displacement64() as usize,
                    one.memory_size().size(),
                )
            })
            .collect::<Vec<_>>();
        let place = |size: usize| {
            let places = stores.iter().filter(move |store| store.1 == size);
            places.map(|store| store.0).max()
        };
        let string = |at: usize| {
            stores.contains(&(at, 16))
                || (stores.contains(&(at, 8)) && stores.contains(&(at + 8, 8)))
        };
        // Two strings of three words each, then a flag.
        if let Some(app) = place(1)
            && let Some(shown) = app.checked_sub(24)
            && string(8)
            && string(shown)
        {
            found.push((one.immediate32to64() as u64, shown, app));
        }
    }
    found.dedup();
    (found.len() == 1).then(|| found[0])
}

/// Whether `code` may give [`NOTHING`] in its first argument.
fn gives_nothing(code: &[Instruction]) -> bool {
    code.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate32to64
            && one.memory_displacement64() == 0
            && one.memory_base() != Register::RSP
            && one.immediate32to64() as u64 == NOTHING
    })
}
