//! Follows what a function's registers and stack hold, as far as its code tells
//! without running it.
use iced_x86::{
    FlowControl, Instruction, InstructionInfoFactory, Mnemonic, OpAccess, OpKind, Register,
};
use std::collections::HashMap;

/// The registers that carry a function's first arguments, in order.
pub const ARGUMENTS: [Register; 6] = [
    Register::RDI,
    Register::RSI,
    Register::RDX,
    Register::RCX,
    Register::R8,
    Register::R9,
];
/// What a call may leave anything in.
const SCRATCH: [Register; 9] = [
    Register::RAX,
    Register::RCX,
    Register::RDX,
    Register::RSI,
    Register::RDI,
    Register::R8,
    Register::R9,
    Register::R10,
    Register::R11,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Value {
    /// The function's argument of this number, moved by this many bytes.
    Argument(usize, i64),
    /// Its stack pointer on entry, moved by this many bytes.
    Stack(i64),
    /// An address in the program.
    Address(usize),
    Number(u64),
    /// What was read at this offset from an argument.
    Field(usize, i64),
}

impl Value {
    fn moved(self, by: i64) -> Option<Self> {
        match self {
            Self::Argument(number, at) => Some(Self::Argument(number, at + by)),
            Self::Stack(at) => Some(Self::Stack(at + by)),
            Self::Address(at) => Some(Self::Address(at.wrapping_add_signed(by as isize))),
            Self::Number(value) => Some(Self::Number(value.wrapping_add_signed(by))),
            Self::Field(..) => None,
        }
    }
}

/// What is known to be held before an instruction runs.
pub struct Held {
    registers: HashMap<Register, Value>,
    stack: HashMap<i64, Value>,
}

impl Held {
    pub fn get(&self, register: Register) -> Option<Value> {
        let value = self.registers.get(&register.full_register()).copied();
        // Only numbers survive being cut short.
        value.filter(|value| register.size() == 8 || matches!(value, Value::Number(_)))
    }

    /// What a call here is given as its argument `number`.
    pub fn argument(&self, number: usize) -> Option<Value> {
        self.get(ARGUMENTS[number])
    }

    /// Where the memory operand of `instruction` lies.
    pub fn place(&self, instruction: &Instruction) -> Option<Value> {
        if instruction.is_ip_rel_memory_operand() {
            return Some(Value::Address(instruction.ip_rel_memory_address() as usize));
        }
        if instruction.memory_index() != Register::None {
            return None;
        }
        self.get(instruction.memory_base())?
            .moved(instruction.memory_displacement64() as i64)
    }

    fn source(&self, instruction: &Instruction) -> Option<Value> {
        match instruction.op1_kind() {
            OpKind::Register => self.get(instruction.op1_register()),
            OpKind::Memory => match self.place(instruction)? {
                Value::Stack(at) => self.stack.get(&at).copied(),
                Value::Argument(number, at) => Some(Value::Field(number, at)),
                _ => None,
            },
            _ => Some(Value::Number(instruction.immediate(1))),
        }
    }
}

/// Shows `see` each instruction of `code`, a function from its start, with what
/// is held before it. Code that is only jumped to goes on with what was held at the
/// first branch to it.
pub fn trace(code: &[Instruction], mut see: impl FnMut(&Instruction, &Held)) {
    let mut held = Held {
        registers: ARGUMENTS
            .iter()
            .enumerate()
            .map(|(number, &register)| (register, Value::Argument(number, 0)))
            .chain([(Register::RSP, Value::Stack(0))])
            .collect(),
        stack: HashMap::new(),
    };
    let mut info = InstructionInfoFactory::new();
    // What the body holds, which an early return gives up and later code still has.
    let mut body = None;
    let mut branches = HashMap::new();
    let mut over = false;
    for one in code {
        if std::mem::take(&mut over)
            && let Some(registers) = branches.remove(&one.ip()).or(body.take())
        {
            held.registers = registers;
        }
        see(one, &held);
        let to = one.op0_register();
        match one.mnemonic() {
            Mnemonic::Push => {
                let value = (one.op0_kind() == OpKind::Register)
                    .then(|| held.get(to))
                    .flatten();
                if let Some(Value::Stack(at)) = held.get(Register::RSP) {
                    store(&mut held.stack, at - 8, value);
                    held.registers.insert(Register::RSP, Value::Stack(at - 8));
                }
                continue;
            }
            Mnemonic::Pop => {
                body.get_or_insert_with(|| held.registers.clone());
                held.registers.remove(&to);
                if let Some(Value::Stack(at)) = held.get(Register::RSP) {
                    held.registers.insert(Register::RSP, Value::Stack(at + 8));
                }
                continue;
            }
            Mnemonic::Mov if one.op0_kind() == OpKind::Memory => {
                if let Some(Value::Stack(at)) = held.place(one) {
                    let value = held.source_of_store(one);
                    store(&mut held.stack, at, value);
                }
                continue;
            }
            Mnemonic::Mov | Mnemonic::Lea | Mnemonic::Add | Mnemonic::Sub | Mnemonic::Xor
                if one.op0_kind() == OpKind::Register && to.size() >= 4 =>
            {
                let value = match one.mnemonic() {
                    Mnemonic::Mov => held.source(one),
                    Mnemonic::Lea => held.place(one),
                    Mnemonic::Xor => (one.op1_kind() == OpKind::Register
                        && one.op1_register() == to)
                        .then_some(Value::Number(0)),
                    Mnemonic::Add if to == Register::RSP => {
                        body = Some(held.registers.clone());
                        held.get(to)
                            .and_then(|value| value.moved(one.immediate(1) as i64))
                    }
                    change
                        if one.op1_kind() != OpKind::Register
                            && one.op1_kind() != OpKind::Memory =>
                    {
                        let by = one.immediate(1) as i64;
                        let by = if change == Mnemonic::Sub { -by } else { by };
                        held.get(to).and_then(|value| value.moved(by))
                    }
                    _ => None,
                };
                set(&mut held.registers, to, value);
                continue;
            }
            _ => {}
        }
        match one.flow_control() {
            FlowControl::Call | FlowControl::IndirectCall => {
                // What gave up stack before it was only done with some arguments.
                body = None;
                for register in SCRATCH {
                    held.registers.remove(&register);
                }
                continue;
            }
            FlowControl::Return
            | FlowControl::UnconditionalBranch
            | FlowControl::IndirectBranch => {
                if one.op_count() > 0 && one.op0_kind() == OpKind::NearBranch64 {
                    let to = branches.entry(one.near_branch_target());
                    to.or_insert_with(|| held.registers.clone());
                }
                over = true;
                continue;
            }
            FlowControl::ConditionalBranch => {
                let to = branches.entry(one.near_branch_target());
                to.or_insert_with(|| held.registers.clone());
                continue;
            }
            _ => {}
        }
        for used in info.info(one).used_registers() {
            let writes = matches!(
                used.access(),
                OpAccess::Write
                    | OpAccess::CondWrite
                    | OpAccess::ReadWrite
                    | OpAccess::ReadCondWrite
            );
            if writes && used.register().is_gpr() {
                held.registers.remove(&used.register().full_register());
            }
        }
    }
}

impl Held {
    fn source_of_store(&self, one: &Instruction) -> Option<Value> {
        match one.op1_kind() {
            OpKind::Register if one.op1_register().size() == 8 => self.get(one.op1_register()),
            OpKind::Register => None,
            _ => Some(Value::Number(one.immediate(1))),
        }
    }
}

fn set(registers: &mut HashMap<Register, Value>, to: Register, value: Option<Value>) {
    match value {
        Some(value) => registers.insert(to.full_register(), value),
        None => registers.remove(&to.full_register()),
    };
}

fn store(stack: &mut HashMap<i64, Value>, at: i64, value: Option<Value>) {
    match value {
        Some(value) => stack.insert(at, value),
        None => stack.remove(&at),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced_x86::{Decoder, DecoderOptions};

    fn seen(bytes: &[u8]) -> Vec<Option<Value>> {
        let code = Decoder::with_ip(64, bytes, 0x1000, DecoderOptions::NONE)
            .iter()
            .collect::<Vec<_>>();
        let mut seen = Vec::new();
        trace(&code, |one, held| {
            if one.flow_control() == FlowControl::Call {
                seen.push(held.argument(0));
            }
        });
        seen
    }

    #[test]
    fn follows_arguments_through_registers_and_the_stack() {
        // push rbx; mov rbx, rsi; lea rdi, [rbx+0x10]; call; mov rdi, [rbx+8]; call
        let saved = [
            0x53, 0x48, 0x89, 0xf3, 0x48, 0x8d, 0x7b, 0x10, 0xe8, 0, 0, 0, 0, 0x48, 0x8b, 0x7b,
            0x08, 0xe8, 0, 0, 0, 0,
        ];
        assert_eq!(
            seen(&saved),
            [Some(Value::Argument(1, 0x10)), Some(Value::Field(1, 8))]
        );
        // sub rsp, 0x18; mov [rsp+8], rdx; call; mov rdi, [rsp+8]; call; call
        let spilled = [
            0x48, 0x83, 0xec, 0x18, 0x48, 0x89, 0x54, 0x24, 0x08, 0xe8, 0, 0, 0, 0, 0x48, 0x8b,
            0x7c, 0x24, 0x08, 0xe8, 0, 0, 0, 0, 0xe8, 0, 0, 0, 0,
        ];
        assert_eq!(
            seen(&spilled),
            [
                Some(Value::Argument(0, 0)),
                Some(Value::Argument(2, 0)),
                None
            ]
        );
    }
}
