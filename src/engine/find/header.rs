//! What draws the name line of a message: the name, the role icon and the badges.
use crate::engine::{index::Index, one};
use iced_x86::{Code, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Header {
    /// `draw(out, &line, window, app) -> out` of an element.
    pub draw: usize,
    /// Where the line keeps its message, an `Arc`.
    pub message: usize,
    /// The byte in the skip jump to patch so every author gets a name line.
    pub any: usize,
    /// `[original_byte, always_draw_byte]` at `any`.
    pub patch: [u8; 2],
}

/// `jne` and `jmp`, by a byte.
const JUMPS: [u8; 2] = [0x75, 0xEB];

/// `row` is what builds a message. `id` is where an `Arc` of a message has its id, its counts included.
pub fn find(index: &Index, row: usize, id: usize, into_any: usize) -> Result<Header, String> {
    let icons = index.users(b"author-role-icon");
    let icons = icons.into_iter().collect::<BTreeSet<_>>();
    let lines = index.users(b"leaderboard-badge").into_iter();
    let lines = lines.filter(|&line| {
        let calls = index.calls(line);
        calls.iter().any(|(_, callee)| icons.contains(callee))
            && calls.iter().any(|&(_, callee)| callee == into_any)
    });
    let draw = one(lines.collect(), "a message's name line")?;

    // It reads the id through the message, which it read off its second argument.
    let code = index.code(draw);
    let line = code
        .iter()
        .find(|one| one.mnemonic() == Mnemonic::Mov && one.op1_register() == Register::RSI)
        .map(|one| one.op0_register())
        .ok_or("the name line keeps nothing")?;
    let mut found = Vec::new();
    for (at, one) in code.iter().enumerate() {
        let reads = one.mnemonic() == Mnemonic::Mov
            && one.op1_kind() == OpKind::Memory
            && one.memory_displacement64() == id as u64;
        if !reads || one.memory_base() == Register::RSP {
            continue;
        }
        let from = code[..at].iter().rev().find(|before| {
            before.mnemonic() == Mnemonic::Mov && before.op0_register() == one.memory_base()
        });
        found.extend(
            from.filter(|from| from.memory_base() == line)
                .map(|from| from.memory_displacement64() as usize),
        );
    }
    let (any, patch) = any(index, &index.code(row), &parts(&code, line))?;
    Ok(Header {
        draw,
        message: one(found, "the message of a name line")?,
        any,
        patch,
    })
}

/// Where the line keeps whether it has each of its parts, which it asks one by one.
fn parts(code: &[Instruction], line: Register) -> Vec<u64> {
    let asks = code.iter().filter(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.memory_base() == line
            && one.memory_size().size() == 1
            && one.immediate(1) == 1
    });
    asks.map(|one| one.memory_displacement64()).collect()
}

/// Whether `slice` starts with `xor eax, eax; [0..=2 movs]; jmp ...`, returning the
/// instruction right after that `jmp`.
fn nothing_block(slice: &[Instruction]) -> Option<&Instruction> {
    const MOVES: usize = 2;
    let [nothing, rest @ ..] = slice else {
        return None;
    };
    if nothing.mnemonic() != Mnemonic::Xor
        || nothing.op0_register() != Register::EAX
        || nothing.op1_register() != Register::EAX
    {
        return None;
    }
    let moves = rest
        .iter()
        .take_while(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && matches!(one.op1_kind(), OpKind::Register | OpKind::Memory)
        })
        .count();
    let [past, next, ..] = &rest[moves.min(rest.len())..] else {
        return None;
    };
    (moves <= MOVES && past.mnemonic() == Mnemonic::Jmp).then_some(next)
}

/// The row skips filling in the `parts` when an author has none of them, in either of two
/// shapes:
/// 1. `jne some` (after 3+ earlier `jne some`), followed by `xor eax, eax; [movs]; jmp past; some:`.
///    Patching the opcode `0x75 -> 0xEB` forces the jump to `some`.
/// 2. `or ...; cmp/test; jne/je nothing`, falling through to `some`, where `nothing` is the
///    `xor eax, eax; [movs]; jmp past` block. Patching the short displacement byte to `0x00`
///    forces fall-through to `some`.
fn any(index: &Index, row: &[Instruction], parts: &[u64]) -> Result<(usize, [u8; 2]), String> {
    const NEAR: usize = 100;
    if parts.len() < 3 {
        return Err("what skips the name line of most messages not found".into());
    }
    let fills_all = |start: usize| {
        parts.iter().all(|part| {
            row[start..].iter().take(NEAR).any(|one| {
                one.op0_kind() == OpKind::Memory
                    && one.memory_size().size() == 1
                    && one.memory_displacement64() == *part
            })
        })
    };

    let mut found = Vec::new();
    for (at, one) in row.iter().enumerate() {
        // Shape 1: `jne some; xor eax, eax; [movs]; jmp past; some:`
        if one.code() == Code::Jne_rel8_64
            && let Some(next) = nothing_block(&row[at + 1..])
            && one.near_branch_target() == next.ip()
            && fills_all(at)
        {
            let others = row[at.saturating_sub(12)..at]
                .iter()
                .filter(|prev| {
                    prev.code() == Code::Jne_rel8_64 && prev.near_branch_target() == next.ip()
                })
                .count();
            if others >= 3 {
                found.push((one.ip() as usize, JUMPS));
                continue;
            }
        }

        // Shape 2: `or ...; cmp/test; jne/je nothing` falling through to `some:`
        if matches!(one.code(), Code::Jne_rel8_64 | Code::Je_rel8_64) {
            let target = one.near_branch_target();
            let ors = row[at.saturating_sub(8)..at]
                .iter()
                .filter(|prev| prev.mnemonic() == Mnemonic::Or)
                .count();
            if ors < 2 {
                continue;
            }
            let nothing = row[at + 1..]
                .iter()
                .take(40)
                .position(|inst| inst.ip() == target);
            if let Some(offset) = nothing
                && nothing_block(&row[at + 1 + offset..]).is_some()
                && fills_all(at)
            {
                let disp_at = one.ip() as usize + 1;
                if let Some(&[disp]) = index.image.read(disp_at, 1)
                    && disp != 0
                {
                    found.push((disp_at, [disp, 0]));
                }
            }
        }
    }
    one(found, "what skips the name line of most messages")
}
