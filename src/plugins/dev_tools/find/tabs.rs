//! The strip of tabs, and what is in it.
use crate::engine::{
    find::{calling, only_calling},
    index::Index,
    one,
};
use iced_x86::{Mnemonic, OpKind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Tabs {
    /// `tabs(out, all) -> out`, the numbers of those in the strip.
    pub strip: usize,
    /// Where how the tools were left is taken over, by `keep(app, left)`: their width, tab,
    /// and whether they are open.
    pub left: usize,
    /// The number of the page of requests.
    pub requests: u8,
}

pub fn tabs(index: &Index) -> Result<Tabs, String> {
    let name = one(
        index.users(b"DESKTOP_DEVTOOLS_TAB_REQUESTS"),
        "the names of the tabs",
    )?;
    let bar = one(index.users(b"devtools-tab-bar"), "the strip of tabs")?;
    let kept = one(
        index.users(b"DISCORD_DESKTOP_DEVTOOLS_OPEN"),
        "how the developer tools were left",
    )?;
    // Alone called by it and by what changes how they are left.
    let mut users = index.users(b"devtools prefs");
    users.push(kept);
    users.sort_unstable();
    let keeps = index.calls(kept).into_iter();
    let keeps = keeps.filter(|&(_, callee)| calling(index, callee) == users);
    Ok(Tabs {
        strip: strip(index, bar)?,
        left: one(
            keeps.map(|(site, _)| site).collect(),
            "what keeps how the tools were left",
        )?,
        requests: number(index, name, b"DESKTOP_DEVTOOLS_TAB_REQUESTS")?,
    })
}

/// What fills a list of bytes, from one of 24 bytes an entry, for the strip alone.
fn strip(index: &Index, bar: usize) -> Result<usize, String> {
    const ENTRY: u64 = 0x18;
    let fills = index.calls(bar).into_iter().filter(|&(_, callee)| {
        let code = index.code(callee);
        let small = index.function(callee).is_some_and(|it| it.len() < 0x200);
        let steps = code.iter().any(|one| {
            matches!(one.mnemonic(), Mnemonic::Add | Mnemonic::Lea)
                && (one.try_immediate(1).ok() == Some(ENTRY)
                    || (one.op1_kind() == OpKind::Memory
                        && one.memory_base() == one.op0_register()
                        && one.memory_displacement64() == ENTRY))
        });
        let bytes = code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.op1_kind() == OpKind::Register
                && one.op1_register().size() == 1
                && one.memory_displacement64() == 0
        });
        small && steps && bytes && only_calling(index, callee, bar)
    });
    one(
        fills.map(|(_, callee)| callee).collect(),
        "the tabs in the strip",
    )
}

/// Which case of the names of the tabs is the one with `key`.
pub(super) fn number(index: &Index, names: usize, key: &[u8]) -> Result<u8, String> {
    let code = index.code(names);
    let range = index
        .function(names)
        .ok_or("the names of the tabs not found")?;
    let table = code
        .iter()
        .take(12)
        .find(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand());
    let table = table.ok_or("the names of the tabs have no table")?;
    let table = table.ip_rel_memory_address() as usize;
    let cases = (0..=u8::MAX).map_while(|case| {
        let word = index.image.read(table + usize::from(case) * 4, 4)?;
        let by = i32::from_le_bytes(word.try_into().ok()?);
        let at = table.wrapping_add_signed(by as isize);
        range.contains(&at).then_some((case, at))
    });
    let named = cases.filter(|&(_, at)| {
        let case = code.iter().skip_while(|one| (one.ip() as usize) < at);
        let mut texts = case
            .take(24)
            .filter(|one| one.is_ip_rel_memory_operand())
            .filter_map(|one| {
                index
                    .image
                    .read(one.ip_rel_memory_address() as usize, key.len())
            })
            .filter(|text| text.starts_with(b"DESKTOP_DEVTOOLS_TAB_"));
        texts.next() == Some(key)
    });
    one(
        named.map(|(case, _)| case).collect(),
        "the page of requests",
    )
}
