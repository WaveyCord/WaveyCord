//! How many arguments a function takes past the first six, which are on the stack.
use crate::engine::index::Index;
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

const WORD: i64 = 8;

/// By how much an instruction moves the stack down.
fn lowers(one: &Instruction) -> i64 {
    let moves = one.op0_register() == Register::RSP && one.op_count() == 2;
    let by = || one.try_immediate(1).unwrap_or(0).cast_signed();
    match one.mnemonic() {
        Mnemonic::Push => WORD,
        Mnemonic::Pop => -WORD,
        Mnemonic::Sub if moves => by(),
        Mnemonic::Add if moves => -by(),
        _ => 0,
    }
}

/// How much of the stack a function has for itself, by what it gives back at its end. One
/// that ends elsewhere tells by what it takes at its start.
fn frame(code: &[Instruction]) -> i64 {
    let end = code.iter().position(|one| one.mnemonic() == Mnemonic::Ret);
    let Some(end) = end else {
        return code.iter().map(lowers).take_while(|by| *by > 0).sum();
    };
    let given = code[..end].iter().rev().map(lowers);
    -given.take_while(|by| *by < 0).sum::<i64>()
}

/// How many arguments a function reads off the stack.
pub fn on_stack(index: &Index, function: usize) -> i64 {
    let code = index.code(function);
    let framed = code.len() >= 2
        && code[0].mnemonic() == Mnemonic::Push
        && code[0].op0_register() == Register::RBP
        && code[1].mnemonic() == Mnemonic::Mov
        && code[1].op0_register() == Register::RBP
        && code[1].op1_register() == Register::RSP;
    let frame = frame(&code);
    let (mut depth, mut most) = (0, 0);
    let mut begun = false;
    for one in &code {
        let memory = (0..one.op_count()).any(|at| one.op_kind(at) == OpKind::Memory)
            && one.memory_index() == Register::None;
        if framed && begun && memory && one.memory_base() == Register::RBP {
            // `rbp` points to the saved `rbp`, one word below the return address.
            let past = one.memory_displacement64().cast_signed() - WORD;
            if (WORD..0x20 * WORD).contains(&past) {
                most = most.max(past / WORD);
            }
        }
        let reads = memory && one.memory_base() == Register::RSP;
        if begun && reads {
            let past = one.memory_displacement64().cast_signed() - depth;
            if (WORD..0x20 * WORD).contains(&past) {
                most = most.max(past / WORD);
            }
        }
        depth += lowers(one);
        begun |= depth >= frame;
        let leaves = matches!(one.mnemonic(), Mnemonic::Ret | Mnemonic::Jmp);
        if begun && (leaves || depth < frame && one.mnemonic() != Mnemonic::Pop) {
            depth = frame;
        }
    }
    most
}
