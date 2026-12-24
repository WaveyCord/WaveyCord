//! Discord's HTTP transport: what sends a request, and what polls for its answer.
use crate::engine::{index::Index, one};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};

#[derive(Debug)]
pub struct Http {
    /// `send(&transport, request) -> future`.
    pub send: usize,
    /// `poll(out, future, context)` of what `send` gives.
    pub poll: usize,
    /// Drops a response.
    pub drop: usize,
    /// The method table of the transport.
    pub transport: usize,
    /// `alloc(size, align)` and `free(pointer, size, align)`.
    pub alloc: usize,
    pub free: usize,
}

/// Where a request keeps its body, and its timeouts.
pub const BODY: u64 = 0x78;
pub const TIMEOUTS: u64 = 0xC8;
/// Where an answer keeps its headers, its body, two more parts, and its status.
pub const HEADERS: u64 = 0x118;
pub const STREAM: u64 = 0x178;
const PARTS: [u64; 4] = [HEADERS, STREAM, 0x1A0, 0x1B8];
pub const STATUS: u64 = 0x1C0;
/// A method table's first method comes after drop, size and alignment.
const FIRST_METHOD: usize = 24;

pub fn find(index: &Index) -> Result<Http, String> {
    let send = one(
        tabled(index, b"client variant didn", |code| {
            [BODY, TIMEOUTS].iter().all(|&offset| {
                code.iter().any(|one| {
                    one.memory_base() == Register::RBX && one.memory_displacement64() == offset
                })
            })
        }),
        "the function that sends a request",
    )?;
    let poll = one(
        tabled(index, b"the request stalled past its idle timeout", answers),
        "the function that polls a request",
    )?;
    let slot = one(index.slots(send), "the transport's method table")?;
    let (alloc, free) = heap(index, &index.code(send))?;
    Ok(Http {
        send,
        poll,
        drop: cleanup(index)?,
        transport: slot - FIRST_METHOD,
        alloc,
        free,
    })
}

/// The functions near `text` that a table leads to and whose code is `like` this.
/// Texts lie back to back, so where one starts is only known to its user.
fn tabled(index: &Index, text: &[u8], like: impl Fn(&[Instruction]) -> bool) -> Vec<usize> {
    const LEAD: usize = 64;
    let near = index
        .text(text)
        .into_iter()
        .flat_map(|at| at.saturating_sub(LEAD)..=at);
    let mut found = index.referrers(near);
    found.retain(|&function| !index.slots(function).is_empty() && like(&index.code(function)));
    found
}

/// Whether `code` writes a streamed body and a status where answers keep them.
fn answers(code: &[Instruction]) -> bool {
    code.iter().any(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Memory
            && one.memory_displacement64() == STREAM
            && one.op1_kind() == OpKind::Immediate32to64
            && one.immediate32to64() == 1
            && code.iter().any(|other| {
                other.mnemonic() == Mnemonic::Mov
                    && other.op0_kind() == OpKind::Memory
                    && other.memory_base() == one.memory_base()
                    && other.memory_displacement64() == STATUS
                    && other.op1_register().size() == 2
            })
    })
}

/// Discord's allocator: what `code` asks for a few aligned bytes, and what
/// follows it both in the program and among its imports.
fn heap(index: &Index, code: &[Instruction]) -> Result<(usize, usize), String> {
    let sets = |one: &Instruction, register| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == register
            && one.op1_kind() == OpKind::Immediate32
    };
    let found = code
        .windows(3)
        .filter(|three| {
            sets(&three[0], Register::EDI)
                && sets(&three[1], Register::ESI)
                && three[1].immediate32() == 8
                && three[2].is_ip_rel_memory_operand()
        })
        .filter_map(|three| {
            let slot = three[2].ip_rel_memory_address() as usize;
            let (alloc, free) = (index.image.word(slot)?, index.image.word(slot + 8)?);
            (index.function(alloc)?.end == free).then_some((alloc, free))
        })
        .collect();
    one(found, "Discord's allocator")
}

/// The function that drops each part of a response in turn. Copies of it all do
/// the same.
fn cleanup(index: &Index) -> Result<usize, String> {
    index
        .search(0x60..0x140, |code| {
            // Past its last jump is only what unwinding does.
            let end = code
                .iter()
                .position(|one| one.flow_control() == FlowControl::UnconditionalBranch);
            let start = &code[..end.unwrap_or(0)];
            let mut own = None;
            let mut parts = Vec::new();
            for one in start {
                if one.mnemonic() == Mnemonic::Mov && one.op1_register() == Register::RDI {
                    own = own.or(Some(one.op0_register()));
                }
                let moved = one.mnemonic() == Mnemonic::Add
                    && [Some(Register::RDI), own].contains(&Some(one.op0_register()));
                if moved {
                    parts.push(one.immediate(1));
                } else if one.mnemonic() == Mnemonic::Lea
                    && one.op0_register() == Register::RDI
                    && Some(one.memory_base()) == own
                {
                    parts.push(one.memory_displacement64());
                }
            }
            parts == PARTS
        })
        .first()
        .copied()
        .ok_or_else(|| "the function that drops a response not found".into())
}
