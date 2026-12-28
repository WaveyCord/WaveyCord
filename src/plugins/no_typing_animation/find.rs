//! What moves the dots that show that someone types. How long an animation takes is given
//! to one of two functions, which tell how far it is by now, or that it does not move.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

/// `phase(id, &animation, window, cx) -> Option<f32>`, and
/// `named(name, length, &animation, window, cx) -> Option<f32>`.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Typing {
    pub phase: usize,
    pub named: usize,
}

/// Seconds and nanoseconds that the dots take, then those with less motion.
pub const TIMES: [(u64, u32); 2] = [(1, 200_000_000), (2, 400_000_000)];

pub fn find(index: &Index) -> Result<Typing, String> {
    let [(seconds, nanoseconds), (slow_seconds, slow_nanoseconds)] = TIMES;
    let times = [seconds, nanoseconds.into(), slow_seconds].map(|time| time as usize);
    let dots = index.words(slow_nanoseconds as usize);
    let dots: Vec<_> = dots
        .into_iter()
        .filter_map(|last| {
            let first = last.checked_sub(24)?;
            let read = [first, first + 8, first + 16].map(|at| index.image.word(at));
            (read == times.map(Some)).then_some(first)
        })
        .collect();
    if dots.is_empty() {
        return Err("how the dots of typing move not found".into());
    }

    let mut asked = dots
        .into_iter()
        .flat_map(|dot| index.references(dot))
        .filter_map(|site| {
            let code = index.code(site);
            let mut after = code.iter().filter(|one| one.next_ip() as usize > site);
            index.callee(after.find(|one| one.mnemonic() == Mnemonic::Call)?)
        })
        .collect::<Vec<_>>();
    asked.sort_unstable();
    asked.dedup();
    let taking = |argument| {
        asked
            .iter()
            .copied()
            .filter(|&function| takes(&index.code(function), argument))
            .collect::<Vec<_>>()
    };
    Ok(Typing {
        phase: one(taking(Register::RSI), "how far an animation is")?,
        named: one(taking(Register::RDX), "how far a named animation is")?,
    })
}

/// Whether the animation is in `argument`: its time with less motion is read, and compared
/// with what stands for there being none.
fn takes(code: &[Instruction], argument: Register) -> bool {
    const NONE: u64 = 1_000_000_000;
    let start = &code[..code.len().min(40)];
    let kept = start.iter().find(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_kind() == OpKind::Register
            && one.op1_kind() == OpKind::Register
            && one.op1_register() == argument
    });
    kept.is_some_and(|kept| {
        start.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op1_kind() == OpKind::Memory
                && one.memory_base() == kept.op0_register()
                && one.memory_displacement64() == 0x18
                && one.memory_size().size() == 4
        })
    }) && start
        .iter()
        .any(|one| one.mnemonic() == Mnemonic::Sub && one.try_immediate(1).ok() == Some(NONE))
}
