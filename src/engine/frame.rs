//! Has code that keeps its stack frame in `rbp`, as all does on macOS, read like code that
//! only goes by the stack pointer. What looks through it then need not know both.
use iced_x86::{Instruction, Mnemonic, OpKind, Register};

/// The instructions of one function, with what is at `[rbp + n]` at `[rsp + m]` instead. Those
/// of one that has no such frame stay as they are.
pub(super) fn flatten(code: &mut Vec<Instruction>) {
    let Some((at, depth)) = frame(code) else {
        return;
    };
    code.remove(at);
    for one in code {
        if one.memory_base() == Register::RBP {
            one.set_memory_base(Register::RSP);
            let offset = one.memory_displacement64().wrapping_add(depth);
            one.set_memory_displacement64(offset);
            one.set_memory_displ_size(8);
        }
    }
}

/// Which instruction has `rbp` be the frame, and how far below that the stack goes.
fn frame(code: &[Instruction]) -> Option<(usize, u64)> {
    let at = code.iter().take(3).position(|one| {
        one.mnemonic() == Mnemonic::Mov
            && one.op0_register() == Register::RBP
            && one.op1_register() == Register::RSP
    })?;
    let mut depth = 0;
    for one in &code[at + 1..] {
        match one.mnemonic() {
            Mnemonic::Push => depth += 8,
            Mnemonic::Sub if one.op0_register() == Register::RSP => {
                if one.op1_kind() == OpKind::Register {
                    return None;
                }
                depth += one.immediate(1);
            }
            // A large frame is touched on the way, page by page.
            Mnemonic::Mov if one.memory_base() == Register::RSP => {}
            _ => break,
        }
    }
    Some((at, depth))
}

#[cfg(test)]
mod tests {
    use super::flatten;
    use iced_x86::{Decoder, DecoderOptions, Instruction, Register};

    fn read(bytes: &[u8]) -> Vec<Instruction> {
        let mut code = Decoder::new(64, bytes, DecoderOptions::NONE)
            .into_iter()
            .collect();
        flatten(&mut code);
        code
    }

    #[test]
    fn a_frame_is_read_by_the_stack_pointer() {
        // push rbp; mov rbp, rsp; push rbx; sub rsp, 0x18; mov [rbp-0x10], rdi; ret
        let code = read(&[
            0x55, 0x48, 0x89, 0xe5, 0x53, 0x48, 0x83, 0xec, 0x18, 0x48, 0x89, 0x7d, 0xf0, 0xc3,
        ]);
        assert_eq!(code.len(), 5);
        assert_eq!(code[3].memory_base(), Register::RSP);
        assert_eq!(code[3].memory_displacement64(), 0x10);
    }

    #[test]
    fn rbp_that_is_no_frame_stays() {
        // push rbp; mov rbp, rdi; mov [rbp+8], rsi; ret
        let code = read(&[0x55, 0x48, 0x89, 0xfd, 0x48, 0x89, 0x75, 0x08, 0xc3]);
        assert_eq!(code[2].memory_base(), Register::RBP);
        assert_eq!(code[2].memory_displacement64(), 8);
    }
}
