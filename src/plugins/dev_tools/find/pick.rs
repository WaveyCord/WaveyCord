//! What has the mouse point at an element, rather than do what it does otherwise.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Pick {
    /// `set(out, mode, window, app) -> out`, which starts or ends it, or tells what was
    /// pointed at.
    pub set: usize,
    /// `moved(view, event, phase, app)`.
    pub moved: usize,
    /// `pressed(view, event, phase, window, app)`.
    pub pressed: usize,
}

pub fn pick(index: &Index) -> Result<Pick, String> {
    const VIEW: &[u8] = b"discord_desktop_devtools::platform::node_highlight::Inspect";
    let of_view = index.users(VIEW);
    let mut set = index.users(b"cdp-inspect-mode");
    set.retain(|function| of_view.contains(function));
    // Each changes the view by a closure, which tells what it is there for.
    let having = |wanted: fn(&Instruction) -> bool| {
        let functions = of_view.iter().copied().filter(|&function| {
            closures(index, function)
                .into_iter()
                .any(|closure| index.code(closure).iter().any(wanted))
        });
        functions.collect::<Vec<_>>()
    };
    let pressed = one(having(left), "a press while pointing")?;
    let mut moved = having(points);
    moved.retain(|&function| function != pressed);
    Ok(Pick {
        set: one(set, "what starts pointing at elements")?,
        moved: one(moved, "moving while pointing")?,
        pressed,
    })
}

/// The closures that `function` gives away, by their tables of methods.
fn closures(index: &Index, function: usize) -> Vec<usize> {
    /// From the start of a table to what calls it.
    const CALL: usize = 0x18;
    let code = index.code(function);
    let tables = code
        .iter()
        .filter(|one| one.mnemonic() == Mnemonic::Lea && one.op0_register() == Register::R9);
    let tables = tables.filter(|one| one.is_ip_rel_memory_operand());
    let calls = tables.filter_map(|one| {
        let at = one.ip_rel_memory_address() as usize + CALL;
        index.image.word(at)
    });
    calls
        .filter(|&call| index.function(call).is_some())
        .collect()
}

/// Whether it looks at whether the left button was pressed.
fn left(one: &Instruction) -> bool {
    one.mnemonic() == Mnemonic::Cmp
        && one.op0_kind() == OpKind::Memory
        && one.memory_size().size() == 1
        && one.memory_displacement64() == 0x10
        && one.try_immediate(1).is_ok_and(|button| button == 2)
}

/// Whether it notes that there is a point.
fn points(one: &Instruction) -> bool {
    one.mnemonic() == Mnemonic::Mov
        && one.op0_kind() == OpKind::Memory
        && one.memory_size().size() == 4
        && one.memory_displacement64() == 0
        && one.memory_base() != Register::RSP
        && one.try_immediate(1).is_ok_and(|some| some == 1)
}
