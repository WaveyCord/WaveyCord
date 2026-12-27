//! How the list of requests puts its columns together.
use crate::engine::{
    find::{calling, only_calling},
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Mnemonic, OpKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many columns there are.
pub const COLUMNS: usize = 10;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Table {
    /// The call of `rows(count, height) -> list`, once for each page.
    pub rows: usize,
    /// `head(out, app, wide, text, width) -> out`, the name of a column. One that is not `wide`
    /// has what the others leave.
    pub head: usize,
    /// The calls of `add(out, heads, head) -> out`, in order.
    pub heads: [usize; COLUMNS],
    /// `cell(out, look, wide, text, width) -> out`, a text in a row.
    pub cell: usize,
    /// The calls of `add(out, row, cell) -> out`, in order.
    pub cells: [usize; COLUMNS],
    /// The first call of `status(out, request) -> out`, into a shared text.
    pub status: usize,
    /// `free(&shared)`, for a text that nobody has anymore.
    pub free: usize,
    /// How large a box and a row are.
    pub sizes: [usize; 2],
}

pub fn table(index: &Index) -> Result<Table, String> {
    let page = one(
        index.users(b"devtools-requests-bodies"),
        "the page of requests",
    )?;
    let row = index.users(b"devtools-requests-row").into_iter();
    let row = one(row.filter(|&it| it != page).collect(), "a row of the list")?;
    let (in_page, in_row) = (index.calls(page), index.calls(row));

    let own = |calls: &[(usize, usize)], within: usize, least: usize| {
        let mut counts = BTreeMap::<usize, usize>::new();
        for call in calls {
            *counts.entry(call.1).or_default() += 1;
        }
        counts.retain(|&callee, count| *count >= least && only_calling(index, callee, within));
        counts.into_keys().collect::<Vec<_>>()
    };
    let head = one(own(&in_page, page, COLUMNS), "the names of the columns")?;
    // Each is added right after it is made.
    let heads = in_page.windows(2).filter(|two| two[0].1 == head);
    let heads = heads.map(|two| two[1]).collect::<Vec<_>>();
    let add = heads.first().ok_or("the names of columns go nowhere")?.1;

    // Few of its own does a row call as often as this.
    let cell = own(&in_row, row, 6);
    let cell = one(cell, "the cells of a row")?;
    let after = in_row
        .windows(2)
        .find(|two| two[0].1 == cell && index.function(two[1].1).is_some());
    let mut counts = in_row.iter().map(|call| call.1).collect::<Vec<_>>();
    counts.retain(|callee| in_row.iter().filter(|call| call.1 == *callee).count() == COLUMNS);
    counts.dedup();
    counts.sort_unstable();
    counts.dedup();
    counts.retain(|callee| {
        in_row
            .windows(2)
            .filter(|two| two[0].1 == cell && two[1].1 == *callee)
            .count()
            > 3
    });
    let into_row = one(counts, "what puts a cell in a row")?;
    after.ok_or("the cells of a row go nowhere")?;
    let cells = in_row.iter().filter(|call| call.1 == into_row);

    let twice = own(&in_row, row, 2);
    let status = in_row.windows(2).find(|two| {
        twice.contains(&two[0].1)
            && two[0].1 != cell
            && in_row
                .iter()
                .any(|call| *call != two[1] && call.1 == two[1].1)
    });
    Ok(Table {
        rows: rows(index)?,
        head,
        heads: sites(heads.iter().filter(|call| call.1 == add).map(|call| call.0))?,
        cell,
        cells: sites(cells.map(|call| call.0))?,
        status: status.ok_or("the status in a row not found")?[0].0,
        free: free(index, cell)?,
        sizes: [size(index, add)?, size(index, into_row)?],
    })
}

/// What opens the page starts to record, and says how high a row is.
fn rows(index: &Index) -> Result<usize, String> {
    const HEIGHT: f32 = 28.0;
    let begin = one(
        index.users(b"Requests can't be recorded: {reason}"),
        "the start of the page of requests",
    )?;
    let sites = calling(index, begin).into_iter().flat_map(|open| {
        let calls = index.calls(open);
        let code = index.code(open).into_iter();
        let heights = code.filter(|one| {
            one.mnemonic() == Mnemonic::Mulss
                && one.is_ip_rel_memory_operand()
                && index.image.read(one.ip_rel_memory_address() as usize, 4)
                    == Some(&HEIGHT.to_le_bytes())
        });
        let sites = heights.filter_map(move |height| {
            let next = calls.iter().find(|call| call.0 > height.ip() as usize)?;
            Some(next.0)
        });
        sites.collect::<Vec<_>>()
    });
    one(sites.collect(), "how high a row is")
}

fn sites(sites: impl Iterator<Item = usize>) -> Result<[usize; COLUMNS], String> {
    let sites = sites.collect::<Vec<_>>();
    let count = sites.len();
    let changed = |_| format!("there are {count} columns");
    sites.try_into().map_err(changed)
}

/// What puts something in another moves that, all of it, to where it is wanted.
fn size(index: &Index, add: usize) -> Result<usize, String> {
    let mut found = Vec::new();
    trace(&index.code(add), |one, held| {
        if one.mnemonic() == Mnemonic::Call
            && held.argument(0) == Some(Value::Argument(0, 0))
            && let Some(Value::Number(size)) = held.argument(2)
        {
            found.push(size as usize);
        }
    });
    found.sort_unstable();
    found.dedup();
    one(found, "how large a box is")
}

/// A cell lets go of its text if it cannot be made: once it was the last to have it, by a
/// call with where the text is.
fn free(index: &Index, cell: usize) -> Result<usize, String> {
    let code = index.code(cell);
    let last = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Dec && one.has_lock_prefix() && one.op0_kind() == OpKind::Memory
    });
    let last = last.ok_or("what lets go of a text not found")?;
    let freed = code[last..].iter().find_map(|one| {
        index
            .callee(one)
            .filter(|_| one.mnemonic() == Mnemonic::Call)
    });
    freed.ok_or_else(|| "what frees a text not found".into())
}
