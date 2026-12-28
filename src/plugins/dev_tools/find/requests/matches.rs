//! What decides which requests are listed.
use crate::engine::{find::calling, index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Matches {
    /// `matches(filter, request) -> bool`.
    pub matches: usize,
    /// `refilter(page, context)`, which lists anew all that match.
    pub refilter: usize,
    /// Where a request has the start and the length of its address.
    pub address: usize,
}

pub fn matches(index: &Index) -> Result<Matches, String> {
    let page = index.naming("/devtools/panels/requests.rs");
    let called = page.iter().flat_map(|&function| {
        let calls = index.calls(function).into_iter();
        calls.map(move |(_, callee)| (callee, function))
    });
    let called = called.collect::<BTreeSet<_>>().into_iter();
    // One by one as they come in, by what names the page's source, and all of them by another.
    let found = called.filter(|&(callee, _)| {
        calling(index, callee).len() > 1 && tells_statuses(&index.code(callee))
    });
    let (matches, one_by_one) = one(found.collect(), "what decides on a request")?;
    let others: Vec<_> = calling(index, matches)
        .into_iter()
        .filter(|&caller| caller != one_by_one)
        .collect();
    let top: Vec<_> = others
        .iter()
        .copied()
        .filter(|&caller| {
            !others
                .iter()
                .any(|&other| calling(index, caller) == [other])
        })
        .collect();
    let all = one(top, "what decides on all requests")?;
    Ok(Matches {
        matches,
        refilter: one(calling(index, all), "what lists the requests anew")?,
        address: address(&index.code(matches))?,
    })
}

/// Whether `code` knows failures, and both kinds of them apart.
fn tells_statuses(code: &[Instruction]) -> bool {
    const LAST: [u32; 2] = [399, 499];
    let compares = |last| {
        code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Cmp
                && one.op1_kind() != OpKind::Register
                && one.op1_kind() != OpKind::Memory
                && one.immediate(1) as u32 == last
        })
    };
    LAST.into_iter().all(compares)
}

/// A request always has a method, and after it an address. The other texts it may lack, for
/// which something is before their start that is looked at first.
fn address(code: &[Instruction]) -> Result<usize, String> {
    let request = code
        .iter()
        .find(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.op1_kind() == OpKind::Register
                && one.op1_register() == Register::RSI
        })
        .ok_or("where a request is kept not found")?
        .op0_register();
    let reads = |one: &&Instruction| {
        [one.op0_kind(), one.op1_kind()].contains(&OpKind::Memory)
            && [request, Register::RSI].contains(&one.memory_base())
            && one.memory_size().size() == 8
    };
    let fields = code.iter().filter(reads);
    let fields = fields
        .map(|one| one.memory_displacement64() as usize)
        .collect::<BTreeSet<_>>();
    let texts = fields.iter().filter(|&&start| {
        start >= 8
            && [start - 8, start + 8, start + 16].map(|at| fields.contains(&at))
                == [false, true, false]
    });
    match texts.copied().collect::<Vec<_>>()[..] {
        [_, address] => Ok(address),
        ref others => Err(format!("a request always has {} texts", others.len())),
    }
}
