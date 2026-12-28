//! What draws the status of someone on a phone as one. Discord only does so for those who
//! are online, which it asks for in every way it draws an avatar.
use crate::engine::{index::Index, one};
use iced_x86::{Code, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mobile {
    /// `online(store, id) -> bool`: whether someone is online on a phone, and not elsewhere.
    pub online: usize,
    /// The bytes that ask for the status to be online: where, what is there, and what is
    /// there to not ask.
    pub asks: [(usize, u8, u8); 2],
    /// `dot(out, &size, status, mobile, typing) -> out` of the shape in an avatar's corner,
    /// and of the holes in it, which are those of the status unless someone is online.
    pub dot: usize,
    /// `still(out, status, mobile, size) -> out` of the same shape while it does not move,
    /// which is that of the status unless someone is online.
    pub still: usize,
}

pub fn find(index: &Index) -> Result<Mobile, String> {
    let online = index.search(0x80..0x200, online);
    let avatar = one(index.users(b"mana-avatar"), "an avatar")?;
    let code = index.code(avatar);
    let mut dots = index.calls(avatar);
    dots.sort_unstable_by_key(|&(_, callee)| callee);
    dots.dedup_by_key(|&mut (_, callee)| callee);
    let dots = dots
        .into_iter()
        .map(|(_, callee)| callee)
        .filter(|&callee| dot(&index.code(callee)));
    let nodes = index
        .search(0x1000..0x4000, |code| node(code).is_some())
        .into_iter()
        .filter_map(|at| node(&index.code(at)));
    Ok(Mobile {
        online: one(online, "who is online on a phone")?,
        asks: [
            shape(&code).ok_or("could not find an avatar's status")?,
            one(nodes.collect(), "the status in a list")?,
        ],
        dot: one(dots.collect(), "the dot of a status")?,
        still: one(
            index.search(0x200..0x800, still),
            "the still dot of a status",
        )?,
    })
}

/// Whether `one` asks if a byte is zero.
fn asks(one: &Instruction) -> bool {
    one.mnemonic() == Mnemonic::Cmp
        && one.op0_kind() == OpKind::Memory
        && one.memory_size().size() == 1
        && one.try_immediate(1).ok() == Some(0)
}

/// Asks three things of what a table has for someone, which are right before its end.
fn online(code: &[Instruction]) -> bool {
    let asked = code
        .iter()
        .filter(|one| asks(one) && (-0x20..0).contains(&one.memory_displacement64().cast_signed()))
        .collect::<Vec<_>>();
    asked.len() == 3
        && asked
            .iter()
            .all(|one| one.memory_base() == asked[0].memory_base())
        && code
            .iter()
            .any(|one| one.mnemonic() == Mnemonic::Setne && one.op0_register() == Register::AL)
}

/// Whether the code before an instruction has the shapes for typing and for a headset, asks
/// if there are any, and empties `plain` for the one of a plain status.
fn shapes(before: &[Instruction], plain: Register) -> bool {
    let becomes = |shape| {
        before.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Register
                && one.try_immediate(1).ok() == Some(shape)
        })
    };
    before.iter().any(asks)
        && becomes(2)
        && becomes(3)
        && before
            .iter()
            .any(|one| one.mnemonic() == Mnemonic::Xor && one.op0_register() == plain)
}

/// `xor plain, plain; cmp status, 0; cmovne shape, plain`, after the shape became one.
/// Moving the shape to itself keeps it.
fn shape(code: &[Instruction]) -> Option<(usize, u8, u8)> {
    let mut found = code.iter().enumerate().filter(|(at, one)| {
        one.code() == Code::Cmovne_r32_rm32
            && one.op1_kind() == OpKind::Register
            && one.len() == 3
            && shapes(&code[at.saturating_sub(28)..*at], one.op1_register())
    });
    let (_, only) = found.next()?;
    let [to, from] = [only.op0_register(), only.op1_register()].map(|one| one.number() as u8);
    let names = |from| 0xC0 | to << 3 | from;
    let at = only.ip() as usize + 2;
    found
        .next()
        .is_none()
        .then_some((at, names(from), names(to)))
}

/// `test status, status; sete tall`, which then is only kept for a phone.
fn dot(code: &[Instruction]) -> bool {
    let sets = |one: &Instruction| one.mnemonic() == Mnemonic::Sete;
    let Some(at) = code.iter().take(14).position(sets) else {
        return false;
    };
    let tests = code[..at].last().is_some_and(|test| {
        test.mnemonic() == Mnemonic::Test && test.op0_register() == test.op1_register()
    });
    tests
        && code.iter().any(|one| {
            one.mnemonic() == Mnemonic::And && one.op0_register() == code[at].op0_register()
        })
}

/// Goes by the status to what it draws, and first of all, for someone online, asks if they
/// are on a phone.
fn still(code: &[Instruction]) -> bool {
    let Some(goes) = code
        .iter()
        .take(24)
        .position(|one| one.mnemonic() == Mnemonic::Jmp && one.op0_kind() == OpKind::Register)
    else {
        return false;
    };
    let by_status = code[..goes].iter().any(|one| {
        one.mnemonic() == Mnemonic::Movzx
            && one.op1_kind() == OpKind::Register
            && one.op1_register() == Register::SIL
    });
    let sized = code[..goes].iter().any(|one| {
        one.mnemonic() == Mnemonic::Movaps
            && one.op1_kind() == OpKind::Register
            && one.op1_register() == Register::XMM0
    });
    let asks = code.get(goes + 1).is_some_and(|test| {
        test.code() == Code::Test_rm8_r8
            && test.op0_register() == Register::DL
            && test.op1_register() == Register::DL
    });
    by_status && sized && asks
}

/// `xor drawn, drawn; test status, status; cmove drawn, shape`, after the shape became one.
fn node(code: &[Instruction]) -> Option<(usize, u8, u8)> {
    /// `cmove` and `cmovae`, by a byte. The latter always moves after a `test`.
    const MOVES: [u8; 2] = [0x44, 0x43];
    let mut found = code.iter().enumerate().filter(|&(at, one)| {
        let before = &code[at.saturating_sub(10)..at];
        let tests = before.last().is_some_and(|test| {
            test.code() == Code::Test_rm8_r8 && test.op0_register() == test.op1_register()
        });
        one.code() == Code::Cmove_r32_rm32 && tests && shapes(before, one.op0_register())
    });
    let (_, only) = found.next()?;
    let [from, to] = MOVES;
    found
        .next()
        .is_none()
        .then_some((only.next_ip() as usize - 2, from, to))
}
