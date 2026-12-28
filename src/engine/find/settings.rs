//! User Settings: what names a page, decides whether it shows, and draws it.
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Settings {
    /// The number of the "Phoenix Dev" page, which only staff see.
    pub page: u8,
    /// `name(out, page) -> out`.
    pub name: usize,
    /// `visible(page, flags) -> bool`.
    pub visible: usize,
    /// `draw(out, span, &[state, data, methods, window, context]) -> out`, or the six
    /// arguments directly when `packed` is false.
    pub draw: usize,
    /// Where `state` keeps the number of the open page.
    pub open: usize,
    /// Whether `draw` takes its arguments packed in a five-word array (`rdx`).
    pub packed: bool,
}

pub fn find(index: &Index) -> Result<Settings, String> {
    let (name, page) = name(index)?;
    let (draw, open, packed) = draw(index)?;
    Ok(Settings {
        page,
        name,
        visible: visible(index, page)?,
        draw,
        open,
        packed,
    })
}

/// The function that jumps by page number to where each title is loaded, and the
/// number that leads to ours.
fn name(index: &Index) -> Result<(usize, u8), String> {
    // The title lies right before its key.
    const TITLE: &[u8] = b"Phoenix DevDESKTOP_PHOENIX_DEV";
    /// How soon a page's code loads its title.
    const SOON: usize = 10;
    let titles = index.text(TITLE);
    let mut found = Vec::new();
    for function in index.referrers(titles.iter().copied()) {
        let code = index.code(function);
        let Some(table) = jump_table(index, function) else {
            continue;
        };
        for (page, target) in table.into_iter().enumerate() {
            let at = code.partition_point(|one| (one.ip() as usize) < target);
            let block = code[at..].iter().take(SOON);
            let ours = block
                .take_while(|one| one.flow_control() != FlowControl::Return)
                .any(|one| {
                    one.is_ip_rel_memory_operand()
                        && titles.contains(&(one.ip_rel_memory_address() as usize))
                });
            if ours && let Ok(page) = u8::try_from(page) {
                found.push((function, page));
            }
        }
    }
    one(found, "the names of the settings pages")
}

/// Where the first jump table in the function at `function` leads, by number.
fn jump_table(index: &Index, function: usize) -> Option<Vec<usize>> {
    const MOST: usize = 256;
    let own = index.function(function)?;
    let code = index.code(function);
    let read = code
        .iter()
        .position(|one| one.mnemonic() == Mnemonic::Movsxd && one.memory_index_scale() == 4)?;
    let table = code[..read].iter().rev().find(|one| {
        one.mnemonic() == Mnemonic::Lea && one.op0_register() == code[read].memory_base()
    })?;
    let table = table.ip_rel_memory_address() as usize;
    let targets = (0..MOST).map_while(|at| {
        let offset = index.image.read(table + at * 4, 4)?;
        let offset = i32::from_le_bytes(offset.try_into().ok()?);
        let target = table.wrapping_add_signed(offset as isize);
        own.contains(&target).then_some(target)
    });
    Some(targets.collect())
}

/// The one function that decides on a page number and flags alone, and knows of
/// `page`.
fn visible(index: &Index, page: u8) -> Result<usize, String> {
    let found = index.search(0x60..0x180, |code| {
        // Mach-O embeds jump tables after `ret` inside the same function range.
        let start = code.first().map_or(0, |one| one.ip());
        let end = code.last().map_or(0, |one| one.next_ip());
        let table = code
            .iter()
            .filter(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand())
            .map(|one| one.ip_rel_memory_address())
            .filter(|&target| target > start && target < end)
            .min()
            .unwrap_or(end);
        let body = &code[..code.partition_point(|one| one.ip() < table)];
        let widens = |one: &iced_x86::Instruction| {
            one.mnemonic() == Mnemonic::Movzx && one.op1_register() == Register::DIL
        };
        let tests_flag = |one: &iced_x86::Instruction| {
            one.mnemonic() == Mnemonic::Test
                && one.op0_register() == Register::SIL
                && one.op1_kind() == OpKind::Immediate8
                && one.immediate8() == 1
        };
        let knows = |one: &iced_x86::Instruction| {
            one.mnemonic() == Mnemonic::Cmp
                && one.op0_kind() == OpKind::Register
                && one.op1_kind() == OpKind::Immediate8to32
                && one.immediate8() == page
        };
        body.iter().any(widens)
            && body.iter().take(8).any(tests_flag)
            && body.iter().any(knows)
            && !body.iter().any(|one| {
                matches!(
                    one.flow_control(),
                    FlowControl::Call | FlowControl::IndirectCall
                )
            })
    });
    one(found, "what decides whether a settings page shows")
}

/// The function that draws every page's loading panel, where it reads which page is
/// open from, and whether its arguments are packed behind `rdx`.
fn draw(index: &Index) -> Result<(usize, usize, bool), String> {
    let mut panels = [
        b"family-center-loading".as_slice(),
        b"accessibility-loading",
        b"billing-loading",
    ]
    .map(|panel| index.users(panel))
    .into_iter();
    let first = panels.next().unwrap_or_default();
    let others = panels.collect::<Vec<_>>();
    let shared = first
        .into_iter()
        .filter(|function| others.iter().all(|users| users.contains(function)))
        .collect();
    let draw = one(shared, "what draws the settings pages")?;
    let mut offsets = Vec::new();
    trace(&index.code(draw), |one, held| {
        let offset = one.memory_displacement64() as usize;
        if offsets.is_empty()
            && one.op_count() > 0
            && (0..2).any(|operand| one.op_kind(operand) == OpKind::Memory)
            && one.memory_size().size() == 1
            && (0x100..0x2000).contains(&offset)
        {
            match held.get(one.memory_base()) {
                Some(Value::Field(2, 0)) => offsets.push((offset, true)),
                Some(Value::Argument(1, 0)) => offsets.push((offset, false)),
                _ => {}
            }
        }
    });
    let (open, packed) = one(offsets, "the number of the open settings page")?;
    Ok((draw, open, packed))
}
