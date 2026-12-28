//! What knows the elements of a window, and the page for them.
use super::tabs::number;
use crate::engine::{
    find::{calling, names_source},
    index::Index,
    one,
};
use iced_x86::{Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Elements {
    /// `panel(out, state, window, app) -> out`, which has the page of the open tab in it.
    pub panel: usize,
    /// `page(out, state) -> out`, a page that gives its room up.
    pub page: usize,
    /// `name(out, tab) -> out`, and the number of that page.
    pub names: usize,
    pub tab: u8,
    /// `write(out, window) -> out`, all elements as JSON, if they are known.
    pub write: usize,
    /// Where a window has the `Arc<AtomicBool>` that tells whether a screen reader is there,
    /// for which alone its elements are known.
    pub reader: usize,
    /// `left(app)`, how the tools are left: their width, tab, and whether they are open.
    pub left: usize,
}

pub fn elements(index: &Index) -> Result<Elements, String> {
    const TAB: &[u8] = b"DESKTOP_DEVTOOLS_TAB_LAYERS";
    let names = one(index.users(TAB), "the names of the tabs")?;
    let inspector = one(
        index.users(b"accessibility-inspector"),
        "Discord's own view of elements",
    )?;
    let code = index.code(inspector);
    let known = code.iter().find(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Register
            && one.op1_kind() == OpKind::Memory
            && one.memory_size().size() == 1
            && one.memory_displacement64() > 0x1000
    });
    let known = known.ok_or("whether elements are known not found")?;
    Ok(Elements {
        panel: one(index.users(b"devtools-tab-bar"), "the developer tools")?,
        page: one(
            index.users(b"Open Verification Layer"),
            "the page of layers",
        )?,
        names,
        tab: number(index, names, TAB)?,
        write: writer(index)?,
        reader: reader(index, known.memory_displacement64())?,
        left: one(
            index.users(b"DISCORD_DESKTOP_DEVTOOLS_OPEN"),
            "how the developer tools were left",
        )?,
    })
}

/// What writes all elements of a window out.
pub(super) fn writer(index: &Index) -> Result<usize, String> {
    let mut write = index.users(b"active_descendant_focus");
    write.retain(|&function| names_source(index, function, "/window/a11y/debug.rs"));
    if write.is_empty() {
        let debug = index.naming("a11y/debug.rs");
        for &function in &debug {
            let callers: Vec<_> = calling(index, function)
                .into_iter()
                .filter(|caller| !debug.contains(caller))
                .collect();
            for caller in callers {
                let adjusts = index.code(caller).iter().any(|one| {
                    one.mnemonic() == Mnemonic::Add
                        && one.op0_register() == Register::RSI
                        && one.try_immediate(1).is_ok_and(|offset| offset > 0x1000)
                });
                if adjusts {
                    write.push(caller);
                }
            }
        }
    }
    one(write, "what writes elements out")
}

/// The flag that each frame starts by looking at, to say whether elements are `known` in it.
fn reader(index: &Index, known: u64) -> Result<usize, String> {
    let mut draws = index.naming("/gpui/src/window.rs");
    draws.sort_unstable();
    draws.dedup();
    let flags = draws.into_iter().flat_map(|function| {
        let code = index.code(function);
        let says = code.iter().position(|one| {
            one.mnemonic() == Mnemonic::Setne
                && one.op0_kind() == OpKind::Memory
                && one.memory_displacement64() == known
        });
        let before = says.map_or(&[][..], |at| &code[at.saturating_sub(8)..at]);
        before.windows(2).find_map(|two| {
            let [arc, flag] = two else { return None };
            let reads = arc.mnemonic() == Mnemonic::Mov
                && arc.op1_kind() == OpKind::Memory
                && flag.mnemonic() == Mnemonic::Movzx
                && flag.op1_kind() == OpKind::Memory
                && flag.memory_base() == arc.op0_register()
                && flag.memory_displacement64() == SHARED as u64;
            reads.then(|| arc.memory_displacement64() as usize)
        })
    });
    one(flags.collect(), "whether a screen reader is there")
}

/// Past the two counts of an `Arc` is what it shares.
pub const SHARED: usize = 0x10;
