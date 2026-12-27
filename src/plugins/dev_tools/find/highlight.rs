//! What marks an element on Discord's window, and where a window has its elements.
use super::elements::writer;
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug)]
pub struct Highlight {
    /// `set(&mark, window, app)`, which takes the mark. There may be none.
    pub set: usize,
    /// `draw(out, &mark, window, context) -> out`, the view that shows it.
    pub draw: usize,
    /// `refresh(window, app)`, which has all of a window drawn anew once nothing is.
    pub refresh: usize,
    /// Where a window has the start of its elements. How many there are is next to it.
    pub nodes: usize,
    /// Where it has its scale, an `f32`: how many pixels one of its own units is.
    pub scale: usize,
    /// Where it has how high it is, in its own units, an `f32`.
    pub height: usize,
}

/// How large an element is.
pub const NODE: usize = 0x88;

pub fn highlight(index: &Index) -> Result<Highlight, String> {
    let set = one(index.users(b"cdp-node-highlight"), "what marks an element")?;
    let draw = one(
        index.naming("/src/platform/node_highlight.rs"),
        "what shows a marked element",
    )?;
    Ok(Highlight {
        set,
        refresh: refresh(index, set)?,
        draw,
        nodes: nodes(&index.code(writer(index)?))?,
        scale: scale(index)?,
        height: height(&index.code(draw))?,
    })
}

/// Marks go on a layer above the window. What adds a layer and what takes one away again are
/// given the window and the app last, and give just these to what has the window drawn.
fn refresh(index: &Index, set: usize) -> Result<usize, String> {
    let mut found = BTreeSet::new();
    let layers = index.calls(set).into_iter().map(|call| call.1);
    for layer in layers.collect::<BTreeSet<_>>() {
        let calls = index.calls(layer);
        trace(&index.code(layer), |one, held| {
            let given = |last| {
                held.argument(0) == Some(Value::Argument(last - 1, 0))
                    && held.argument(1) == Some(Value::Argument(last, 0))
            };
            if one.mnemonic() == Mnemonic::Call && (3..6).any(given) {
                let callee = calls.iter().find(|call| call.0 == one.ip() as usize);
                found.extend(callee.map(|call| call.1));
            }
        });
    }
    one(found.into_iter().collect(), "what has a window drawn")
}

/// The label of a mark goes below it if there is room, for which it looks at how high the
/// window is, and at no other number of that.
fn height(code: &[Instruction]) -> Result<usize, String> {
    /// Only a window is that large.
    const FAR: u64 = 0x3000;
    let reads = code.iter().filter(|one| {
        one.mnemonic() == Mnemonic::Movss
            && one.op1_kind() == OpKind::Memory
            && !one.is_ip_rel_memory_operand()
            && one.memory_displacement64() > FAR
    });
    let reads = reads.map(|one| one.memory_displacement64() as usize);
    let reads = reads.collect::<BTreeSet<_>>();
    one(reads.into_iter().collect(), "how high a window is")
}

/// All that is painted is scaled, so it is what GPUI reads by far the most of a window's
/// numbers.
fn scale(index: &Index) -> Result<usize, String> {
    /// Only a window is that large.
    const FAR: u64 = 0x3000;
    let mut reads = BTreeMap::<u64, usize>::new();
    for function in index.naming("/gpui/src/window.rs") {
        for one in index.code(function) {
            let at = one.memory_displacement64();
            if one.mnemonic() == Mnemonic::Movss
                && one.op1_kind() == OpKind::Memory
                && (FAR..FAR * 4).contains(&at)
            {
                *reads.entry(at).or_default() += 1;
            }
        }
    }
    let mut reads = reads
        .into_iter()
        .map(|(at, count)| (count, at))
        .collect::<Vec<_>>();
    reads.sort_unstable();
    match reads[..] {
        [.., (second, _), (most, at)] if most > second * 3 => Ok(at as usize),
        _ => Err("the scale of a window not found".into()),
    }
}

/// What writes the elements out goes through all of them: it looks at whether there are any,
/// then has their start and count, and from both their end.
fn nodes(code: &[Instruction]) -> Result<usize, String> {
    let known = code.iter().find(|one| {
        one.mnemonic() == Mnemonic::Cmp
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RSI
            && one.try_immediate(1).is_ok_and(|none| none == u64::MAX)
    });
    let known = known.ok_or("whether elements are known not found")?;
    let start = known.memory_displacement64() + 8;
    let has = |at: u64| {
        code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op1_kind() == OpKind::Memory
                && one.memory_base() == Register::RSI
                && one.memory_displacement64() == at
        })
    };
    // Their size, as a shift by seven and eight more.
    let sized = code.windows(2).any(|two| {
        two[0].mnemonic() == Mnemonic::Shl
            && two[0].try_immediate(1).is_ok_and(|by| 1 << by == NODE - 8)
            && two[1].mnemonic() == Mnemonic::Lea
            && two[1].memory_index_scale() == 8
    });
    if has(start) && has(start + 8) && sized {
        return Ok(start as usize);
    }
    Err("where a window has its elements not found".into())
}
