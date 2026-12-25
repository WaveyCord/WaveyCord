//! What draws the status of someone on a phone as one. Discord only does so for those who
//! are online, which it asks for in every way it draws an avatar.
use crate::engine::{index::Index, one};
use iced_x86::{Code, Instruction, Mnemonic, OpKind, Register};

#[derive(Clone, Copy, Debug)]
pub struct Mobile {
    /// `online(store, id) -> bool`: whether someone is online on a phone, and not elsewhere.
    pub online: usize,
    /// The bytes that ask for the status to be online: where, what is there, and what is
    /// there to not ask.
    pub asks: [(usize, u8, u8); 3],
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
        .filter_map(|(_, callee)| dot(&index.code(callee)));
    let nodes = index
        .search(0x1000..0x4000, |code| node(code).is_some())
        .into_iter()
        .filter_map(|at| node(&index.code(at)));
    Ok(Mobile {
        online: one(online, "who is online on a phone")?,
        asks: [
            shape(&code).ok_or("could not find an avatar's status")?,
            one(dots.collect(), "the dot of a status")?,
            one(nodes.collect(), "the status in a list")?,
        ],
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
            && shapes(&code[at.saturating_sub(18)..*at], one.op1_register())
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
fn dot(code: &[Instruction]) -> Option<(usize, u8, u8)> {
    /// `sete` and `setae`, by a byte. The latter is always so after a `test`.
    const SETS: [u8; 2] = [0x94, 0x93];
    let (at, set) = code
        .iter()
        .enumerate()
        .take(14)
        .find(|(_, one)| one.mnemonic() == Mnemonic::Sete)?;
    let test = code[..at].last()?;
    let keeps = |one: &Instruction| {
        one.mnemonic() == Mnemonic::And && one.op0_register() == set.op0_register()
    };
    let asks = test.mnemonic() == Mnemonic::Test && test.op0_register() == test.op1_register();
    (asks && code.iter().any(keeps)).then(|| {
        let [from, to] = SETS;
        (set.next_ip() as usize - 2, from, to)
    })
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
