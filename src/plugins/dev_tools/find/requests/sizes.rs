//! Where the tools over the list of requests are told how large to be.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

/// Mana has three sizes for each, and these are of the middle one.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Sizes {
    /// Where the code has that size itself: of the filters by status, and of the one for
    /// failures.
    pub bytes: [usize; 2],
    /// The calls of `add(out, parent, button) -> out`: to stop or record, to clear, and the
    /// two that export.
    pub buttons: [usize; 4],
    /// The call of `add(out, parent, button) -> out` for the one that pauses, if it is there.
    pub pause: usize,
    /// The call of `add(out, parent, field) -> out`, and where a field has its size.
    pub field: usize,
    /// The three calls after it of `add(out, parent, list) -> out`, of what else there is to
    /// filter by.
    pub lists: [usize; 3],
    pub field_size: usize,
    /// `new(out, editor) -> out` of a field, and `named(out, field, name) -> out`, which
    /// tells screen readers what it is for.
    pub field_new: usize,
    pub field_named: usize,
}

pub const MIDDLE: u8 = 1;

pub fn sizes(index: &Index) -> Result<Sizes, String> {
    let page = one(
        index.users(b"devtools-requests-bodies"),
        "the page of requests",
    )?;
    let calls = index.calls(page);
    let code = index.code(page);
    let after = |text: &[u8]| {
        let places = index.text(text);
        let named = code.iter().find(|one| {
            one.is_ip_rel_memory_operand()
                && places.contains(&(one.ip_rel_memory_address() as usize))
        });
        named.map(|one| one.ip() as usize)
    };

    let pills = index.users(b"devtools-requests-status").into_iter();
    let pills = one(
        pills.filter(|&it| it != page).collect(),
        "the filters by status",
    )?;
    let failures =
        after(b"devtools-requests-failures").ok_or("the filter for failures not found")?;
    let next = |from: usize, far: u64| {
        let later = code.iter().filter(move |one| one.ip() as usize > from);
        let mut sized = later.filter(|one| middle(one) && one.memory_displacement64() >= far);
        sized
            .next()
            .map(immediate)
            .ok_or("the size of a filter not found")
    };
    let within = |function: usize, what: &str| {
        let code = index.code(function);
        one(
            code.iter()
                .filter(|one| middle(one))
                .map(immediate)
                .collect(),
            what,
        )
    };

    // A button, one that may be missing, and a button again.
    let bodies = after(b"devtools-requests-bodies").ok_or("the switch not found")?;
    let tools = calls.windows(3).find(|three| {
        three[0].0 > bodies
            && three[0].1 == three[2].1
            && three[0].1 != three[1].1
            && index.callers(three[0].1).len() > 100
            && index.callers(three[1].1).len() < 100
    });
    let tools = tools.ok_or("the tools for requests not found")?;
    let buttons = calls.iter().filter(|call| call.1 == tools[0].1);
    let buttons = buttons.map(|call| call.0).collect::<Vec<_>>();
    let count = buttons.len();

    // Its name is looked up and given to it, and then it is added.
    let name = after(b"DESKTOP_DEVTOOLS_REQUESTS_FILTER").ok_or("the search not found")?;
    let name = calls.partition_point(|call| call.0 < name);
    let field = calls
        .get(name + 2)
        .ok_or("where the search goes not found")?;
    // The box around it goes the same way as theirs.
    let [_, first, second, third] = calls
        .get(name + 3..name + 7)
        .and_then(|four| <[(usize, usize); 4]>::try_from(four).ok())
        .filter(|four| four.iter().all(|call| call.1 == four[0].1))
        .ok_or("where the lists to filter by go not found")?;
    let made = calls[..name]
        .last()
        .ok_or("what makes the search not found")?;
    Ok(Sizes {
        bytes: [
            within(pills, "the size of the filters by status")?,
            next(failures, 0x80)?,
        ],
        buttons: buttons
            .try_into()
            .map_err(|_| format!("there are {count} tools for requests"))?,
        pause: tools[1].0,
        field: field.0,
        lists: [first.0, second.0, third.0],
        field_size: field_size(index, made.1)?,
        field_new: made.1,
        field_named: calls[name + 1].1,
    })
}

fn middle(one: &Instruction) -> bool {
    one.mnemonic() == Mnemonic::Mov
        && one.op0_kind() == OpKind::Memory
        && one.op1_kind() == OpKind::Immediate8
        && one.immediate8() == MIDDLE
}

/// Where an instruction has the byte that it ends with.
fn immediate(one: &Instruction) -> usize {
    one.next_ip() as usize - 1
}

/// A new field is of the middle size, which is the lowest of four bytes written either as
/// a 32-bit immediate or coalesced into an 8-byte `movabs` store, the last of which is 2.
fn field_size(index: &Index, new: usize) -> Result<usize, String> {
    let code = index.code(new);
    let is_size_word = |word: u32| word as u8 == MIDDLE && word >> 24 == 2;
    let mut found = Vec::new();
    let mut loaded: Option<(Register, u64)> = None;
    for one in &code {
        if one.mnemonic() != Mnemonic::Mov {
            continue;
        }
        if one.op0_kind() == OpKind::Register && one.op1_kind() == OpKind::Immediate64 {
            loaded = Some((one.op0_register(), one.immediate64()));
            continue;
        }
        if one.op0_kind() != OpKind::Memory || one.memory_base() == Register::RSP {
            continue;
        }
        let base = one.memory_displacement64() as usize;
        if one.memory_size().size() == 4
            && one.op1_kind() == OpKind::Immediate32
            && is_size_word(one.immediate32())
        {
            found.push(base);
        } else if one.memory_size().size() == 8
            && one.op1_kind() == OpKind::Register
            && let Some((reg, value)) = loaded
            && reg == one.op1_register()
        {
            let bytes = value.to_le_bytes();
            for shift in 0..=4 {
                let word = u32::from_le_bytes([
                    bytes[shift],
                    bytes[shift + 1],
                    bytes[shift + 2],
                    bytes[shift + 3],
                ]);
                if is_size_word(word) {
                    found.push(base + shift);
                }
            }
        }
    }
    one(found, "how large the search is")
}
