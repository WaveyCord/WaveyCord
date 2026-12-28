//! Where the page of requests puts its parts together.
mod details;
mod matches;
mod sizes;
mod table;

use crate::engine::{index::Index, one};
pub use details::{Details, details};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
pub use matches::{Matches, matches};
use serde::{Deserialize, Serialize};
pub use sizes::{MIDDLE, Sizes, sizes};
use std::collections::BTreeSet;
pub use table::{COLUMNS, Table, table};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Requests {
    /// `page(out, page, window, context) -> out`.
    pub page: usize,
    /// The call of `add(out, parent, switch) -> out`, of the switch in the toolbar.
    pub switch: usize,
    /// The call of `add(out, parent, element) -> out`, of the list.
    pub list: usize,
    /// The call after it of `details(out, page, window, context) -> out`, of the selected
    /// request. There may be none.
    pub details: usize,
    /// The call of `tall(out, div, length) -> out` that has the details be below the list.
    pub tall: usize,
    /// The call of `full(out, div) -> out` that has them be as wide as the page.
    pub wide: usize,
    /// The calls of `add(out, parent, tabs) -> out` over the details, and of
    /// `add(out, parent, button) -> out` that has what closes them come after.
    pub bar: [usize; 2],
    /// `clip(out, div) -> out`, which has what does not fit in a box out of sight.
    pub clip: usize,
}

pub fn requests(index: &Index) -> Result<Requests, String> {
    const SWITCH: &[u8] = b"devtools-requests-bodies";
    let page = one(index.users(SWITCH), "the page of requests")?;
    let panel = one(
        index.users(b"devtools-requests-detail-close"),
        "the details of a request",
    )?;
    let calls: Vec<_> = index
        .calls(page)
        .into_iter()
        .filter(|&(_, callee)| index.function(callee).is_some())
        .collect();
    let shown = calls.iter().position(|call| call.1 == panel);
    let shown = shown.ok_or("where the details of a request go not found")?;
    let list = calls[..shown].last();
    let list = list.ok_or("where the list goes not found")?;
    // All goes into the page the same way.
    if calls.iter().filter(|call| call.1 == list.1).count() < 3 {
        return Err("the list goes somewhere else".into());
    }
    let (new, tall, wide) = frame(index, panel)?;
    // The page has more that are.
    if calls.iter().filter(|call| call.1 == wide.1).count() < 3 {
        return Err("the details are as wide as something else".into());
    }

    // The toolbar has a button, one that may be missing, a button, then the switch. A box
    // of its own for the next starts after that.
    let names = index.text(SWITCH);
    let code = index.code(page);
    let named = code.iter().find(|one| {
        one.is_ip_rel_memory_operand() && names.contains(&(one.ip_rel_memory_address() as usize))
    });
    let named = named.ok_or("the name of the switch not found")?.ip() as usize;
    let switch = calls.windows(5).find(|five| {
        let [first, maybe, third, switch, next] = [0, 1, 2, 3, 4].map(|at| five[at].1);
        five[0].0 > named
            && first == third
            && ![first, maybe].contains(&switch)
            && first != maybe
            && next == new
    });
    let clips = calls.iter().map(|call| call.1).collect::<BTreeSet<_>>();
    let clips = clips
        .into_iter()
        .filter(|&each| clips_both(&index.code(each)));
    let switch = switch.ok_or("where the switch goes not found")?;
    // What closes the details is added like the first of the tools.
    let button = switch[0].1;
    let inside: Vec<_> = index
        .calls(panel)
        .into_iter()
        .filter(|&(_, callee)| index.function(callee).is_some())
        .collect();
    let bars = inside.windows(2).filter(|two| two[1].1 == button);
    let bars = bars.map(|two| [two[0].0, two[1].0]).collect::<Vec<_>>();
    Ok(Requests {
        bar: one(bars, "the bar over the details")?,
        page,
        switch: switch[3].0,
        list: list.0,
        details: calls[shown].0,
        tall,
        wide: wide.0,
        clip: one(clips.collect(), "what clips a box")?,
    })
}

/// The details are as tall as a part of the page, which is a length in one register. They
/// are at least so many units tall too, and then as wide as the page. Gives what makes a box
/// first, and last the call for the width with what it calls.
fn frame(index: &Index, panel: usize) -> Result<(usize, usize, (usize, usize)), String> {
    /// What tells a part of the parent from other lengths.
    const PART: u32 = 2;
    let calls: Vec<_> = index
        .calls(panel)
        .into_iter()
        .filter(|&(_, callee)| index.function(callee).is_some())
        .collect();
    let code = index.code(panel);
    let parts = code.iter().filter(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::RDX
            && one.op1_kind() == OpKind::Immediate64
            && one.immediate64() as u32 == PART
            && (0.1..0.9).contains(&f32::from_bits((one.immediate64() >> 32) as u32))
    });
    let sites = parts.filter_map(|part| {
        let next = calls.partition_point(|call| call.0 < part.ip() as usize);
        Some((
            calls.get(next.checked_sub(2)?)?.1,
            calls.get(next)?.0,
            *calls.get(next + 3)?,
        ))
    });
    one(sites.collect(), "how tall the details are")
}

/// Whether `code` hides what is over the sides, and over the top and the bottom. The two
/// are next to each other in a style.
fn clips_both(code: &[Instruction]) -> bool {
    const HIDDEN: u8 = 2;
    let hides = code.iter().filter(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.op1_kind() == OpKind::Immediate8
            && one.immediate8() == HIDDEN
    });
    let fields = hides
        .map(|one| one.memory_displacement64())
        .collect::<BTreeSet<_>>();
    fields.iter().any(|field| fields.contains(&(field + 1)))
}
