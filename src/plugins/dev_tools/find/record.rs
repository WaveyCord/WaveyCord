//! What the network recorder gets to see of a request, before it leaves most of that out.
use super::recorder::address;
use crate::engine::{
    find::{calling, only_calling},
    index::Index,
    one,
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Record {
    /// The call of `start(ids, method, length, url, length) -> entry`, null if nothing is
    /// recorded.
    pub start: usize,
    /// The calls of `keep(out, headers) -> out`, which keeps few of them: of what is sent,
    /// then of what is answered.
    pub headers: [usize; 2],
    /// The call of `answered(&entry, status, reason, length, headers)`.
    pub answered: usize,
    /// `clean(out, kind, body, length) -> out`.
    pub clean: usize,
    /// `finish(&entry, answer, request, …)`, with what was made of both bodies.
    pub finish: usize,
    /// Where a recorded entry has what the page gets to see of it.
    pub entry: usize,
    /// Where that has its number.
    pub number: usize,
    /// Where the page has the selected one.
    pub selected: usize,
}

pub fn record(index: &Index) -> Result<Record, String> {
    let start = index
        .function(address(index)?)
        .ok_or("the start of a recorded request not found")?
        .start;
    let send = one(calling(index, start), "what sends and records a request")?;
    let calls = index.calls(send);
    let first = calls.iter().position(|call| call.1 == start);
    let first = first.ok_or("where a request is recorded not found")?;

    // The headers are gone through right before those to keep are picked.
    let pairs = calls.windows(2).enumerate().skip(first);
    let pairs = pairs.filter(|(_, two)| {
        let same = calls
            .windows(2)
            .filter(|other| other[0].1 == two[0].1 && other[1].1 == two[1].1);
        same.count() == 2 && only_calling(index, two[1].1, send)
    });
    let pairs = pairs.map(|(at, two)| (at + 1, two[1])).collect::<Vec<_>>();
    let [(_, asks), (last, answers)] = pairs[..] else {
        return Err(format!("headers are recorded {} times", pairs.len()));
    };
    if asks.1 != answers.1 {
        return Err("headers are recorded in two ways".into());
    }
    let answered = calls.get(last + 1);

    let clean = index.users(b"unreadable").into_iter().filter(|&function| {
        let bodies = calling(index, function);
        bodies.len() == 1 && index.call_sites(function).count() == 2
    });
    let clean = clean.filter(|&function| kept(index, function).is_some());
    let clean = one(clean.collect(), "what cleans a body")?;
    let (finish, entry) = kept(index, clean).ok_or("where bodies go not found")?;
    let (number, selected) = numbers(index)?;
    Ok(Record {
        start: calls[first].0,
        headers: [asks.0, answers.0],
        answered: answered
            .ok_or("where the headers of an answer go not found")?
            .0,
        clean,
        finish,
        entry,
        number,
        selected,
    })
}

/// What the only one that calls `clean` gives both bodies to, and where that has the entry
/// behind a lock.
fn kept(index: &Index, clean: usize) -> Option<(usize, usize)> {
    let bodies = *calling(index, clean).first()?;
    let calls = index.calls(bodies);
    let found = calls.iter().filter_map(|call| {
        let twice = calls.iter().filter(|other| other.1 == call.1).count() == 2;
        let code = twice.then(|| index.code(call.1))?;
        let lock = code
            .iter()
            .position(|one| one.mnemonic() == Mnemonic::Cmpxchg && one.has_lock_prefix())?;
        let locked = &code[lock];
        // Nothing is in it once the entry is gone.
        let entry = code[lock..].iter().take(4).find(|one| {
            one.mnemonic() == Mnemonic::Cmp
                && one.op0_kind() == OpKind::Memory
                && one.memory_base() == locked.memory_base()
                && one.memory_displacement64() == locked.memory_displacement64() + 8
        })?;
        Some((call.1, entry.memory_displacement64() as usize))
    });
    let mut found = found.collect::<Vec<_>>();
    found.dedup();
    one(found, "where bodies go").ok()
}

/// A line of the list is marked if its number is that of the selected request.
fn numbers(index: &Index) -> Result<(usize, usize), String> {
    let page = index.users(b"devtools-requests-bodies");
    let lines = index.users(b"devtools-requests-row").into_iter();
    let line = one(
        lines.filter(|it| !page.contains(it)).collect(),
        "a line of the list",
    )?;
    let same = |two: &[Instruction]| {
        let (read, compare) = (&two[0], &two[1]);
        let fits = read.mnemonic() == Mnemonic::Mov
            && read.op0_register() == Register::RAX
            && read.op1_kind() == OpKind::Memory
            && compare.mnemonic() == Mnemonic::Cmp
            && compare.op0_register() == Register::RAX
            && compare.op1_kind() == OpKind::Memory
            && read.memory_base() != compare.memory_base();
        let (page, number) = (
            read.memory_displacement64() as usize,
            compare.memory_displacement64() as usize,
        );
        (fits && page > number).then(|| (number, page - number))
    };
    let mut found: Vec<_> = index.code(line).windows(2).filter_map(same).collect();
    if found.is_empty() {
        found = calling(index, line)
            .into_iter()
            .flat_map(|caller| {
                index
                    .code(caller)
                    .windows(2)
                    .filter_map(same)
                    .collect::<Vec<_>>()
            })
            .collect();
    }
    one(found, "the number of a request")
}
