//! The nodes that messages are drawn with, and the views that draw them.
use super::calling;
use crate::engine::{
    index::Index,
    one,
    trace::{Value, trace},
};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Where a view's method table draws it as one node, then as a list.
pub const DRAW: [usize; 2] = [0x48, 0x50];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Nodes {
    /// Makes a node that shows nothing.
    pub empty: usize,
    /// `child(node, child) -> node`.
    pub child: usize,
    /// `push(node, &string) -> node`.
    pub text: usize,
    /// `typography(node, style: u32) -> node`.
    pub typography: usize,
    /// `color(node, rgba: u32) -> node`, of text.
    pub color: usize,
    /// `style(&node) -> &mut StyleRefinement`.
    pub style: usize,
    /// `list(out, node) -> out`, a `Vec` holding `node`.
    pub list: usize,
    /// Those of a message's attachments, then of its embeds.
    pub views: [View; 2],
}

/// A kind of view, by its method table and where it keeps its message's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct View {
    pub methods: usize,
    pub message: usize,
}

impl Nodes {
    /// Whether `builder` is a copy of the one that adds a node to a node.
    pub fn adds_child(&self, index: &Index, builder: usize) -> bool {
        added(index, builder) == Some(0) && body(index, builder).1 == body(index, self.child).1
    }

    /// Whether `builder` ends in adding something to a node as [`Self::child`] does.
    pub fn takes_over(&self, index: &Index, builder: usize) -> bool {
        let adds = body(index, self.child).1.pop();
        adds.is_some() && body(index, builder).1.pop() == adds
    }
}

/// `text_color` is where a style keeps its text's color.
pub fn find(index: &Index, text_color: usize) -> Result<Nodes, String> {
    let views = [
        view(index, "row_attachments/hooks.rs")?,
        view(index, "row_embeds_hooks.rs")?,
    ];
    let drawn = |view: View, as_list: usize| {
        let draw = index.image.word(view.methods + DRAW[as_list]);
        draw.map(|draw| index.calls(draw)).unwrap_or_default()
    };
    // Both kinds start from, or fall back to, the same empty node.
    let [attachments, embeds] = views.map(|view| {
        let calls = drawn(view, 0).into_iter().map(|(_, callee)| callee);
        calls.collect::<BTreeSet<_>>()
    });
    let empty = one(
        attachments.intersection(&embeds).copied().collect(),
        "the empty node",
    )?;
    // Attachments drawn as a list end in turning their one node into it.
    let list = drawn(views[0], 1)
        .last()
        .map(|&(_, callee)| callee)
        .ok_or("attachments make no list of nodes")?;

    // Whatever starts from an empty node goes on to build it up.
    let builders = calling(index, empty)
        .into_iter()
        .flat_map(|function| index.calls(function))
        .map(|(_, callee)| callee)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|&builder| index.function(builder).is_some_and(|own| own.len() < 0x140))
        .collect::<Vec<_>>();
    // There is a copy of this for every crate that uses it, all the same.
    let (color, style) = builders
        .iter()
        .filter_map(|&builder| Some((builder, colors(index, builder, text_color)?)))
        .max_by_key(|&(builder, _)| (index.callers(builder).len(), builder))
        .ok_or("what colors a node's text not found")?;
    // Like the style, children are reached by opening the node up.
    let open = index.calls(style).first().map(|&(_, callee)| callee);
    let adds = |kind: u32| {
        builders
            .iter()
            .copied()
            .filter(|&builder| {
                added(index, builder) == Some(kind)
                    && body(index, builder).1.first().copied() == open
            })
            .max_by_key(|&builder| index.callers(builder).len())
    };
    let child = adds(0).ok_or("what adds a node to a node not found")?;
    let text = adds(1).ok_or("what adds text to a node not found")?;
    Ok(Nodes {
        empty,
        child,
        text,
        typography: typography(index, &builders)?,
        color,
        style,
        list,
        views,
    })
}

/// `saturate(node, f32) -> node`, of all that is in it: a page of Discord's that shows what
/// it can draw has something gray, which is not saturated at all.
pub fn saturate(index: &Index) -> Result<usize, String> {
    let shown = index.users(b"grayscale(100%)").into_iter();
    let shown = shown.flat_map(|function| index.calls(function));
    let found = shown.map(|(_, callee)| callee).filter(|&each| {
        // It keeps a whole number, one more than how many hundredths there are.
        index.function(each).is_some_and(|own| own.len() < 0xC0)
            && index
                .code(each)
                .iter()
                .any(|one| one.mnemonic() == Mnemonic::Inc && one.op0_register().is_gpr8())
    });
    one(found.collect(), "what takes the color out of a node")
}

/// The code of `function` up to where it returns, and what that calls.
fn body(index: &Index, function: usize) -> (Vec<Instruction>, Vec<usize>) {
    let mut code = index.code(function);
    let end = code.iter().position(|one| {
        matches!(
            one.flow_control(),
            FlowControl::Return | FlowControl::IndirectBranch | FlowControl::UnconditionalBranch
        )
    });
    code.truncate(end.map_or(0, |end| end + 1));
    let calls = code.iter().filter_map(|one| index.callee(one)).collect();
    (code, calls)
}

/// The kind of child that `builder` adds, if that is all it does: it makes room in
/// the node, then moves in the child, whose kind it has written before it twice.
fn added(index: &Index, builder: usize) -> Option<u32> {
    let (code, calls) = body(index, builder);
    let kinds = code
        .iter()
        .filter(|one| {
            one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.op1_kind() == OpKind::Immediate32
                && one.memory_size().size() == 4
        })
        .map(Instruction::immediate32)
        .collect::<Vec<_>>();
    match (&kinds[..], calls.len()) {
        (&[first, second], 2) if first == second => Some(first),
        _ => None,
    }
}

/// The most used builder that sets a style's number. Each crate has a copy, which
/// all go on to the same code; one for another kind of element does not.
fn typography(index: &Index, builders: &[usize]) -> Result<usize, String> {
    let mut copies = BTreeMap::<usize, Vec<usize>>::new();
    for &builder in builders {
        if typesets(&index.code(builder))
            && let Some(&then) = body(index, builder).1.last()
            && let Some(then) = index.function(then)
        {
            copies.entry(then.len()).or_default().push(builder);
        }
    }
    copies
        .into_values()
        .max_by_key(Vec::len)
        .into_iter()
        .flatten()
        .max_by_key(|&builder| index.callers(builder).len())
        .ok_or_else(|| "what sets a node's typography not found".into())
}

/// Whether `code` only adds a flag to a node and a style's number, and passes them
/// on.
fn typesets(code: &[Instruction]) -> bool {
    let flag = code
        .iter()
        .position(|one| one.mnemonic() == Mnemonic::Movzx && one.op0_register() == Register::EDX);
    let leaves = code.iter().position(|one| {
        matches!(
            one.flow_control(),
            FlowControl::UnconditionalBranch | FlowControl::IndirectBranch
        )
    });
    flag.zip(leaves).is_some_and(|(flag, leaves)| {
        flag < leaves
            && leaves < 20
            && code[..flag]
                .iter()
                .filter(|one| {
                    matches!(
                        one.flow_control(),
                        FlowControl::Call | FlowControl::IndirectCall
                    )
                })
                .count()
                == 1
            && code[flag..leaves]
                .iter()
                .any(|one| one.mnemonic() == Mnemonic::Mov && one.op0_register() == Register::ESI)
    })
}

/// What gives the style that `builder` colors the text of, if it does that: it
/// converts the color it is given, then has it written at `text_color`.
fn colors(index: &Index, builder: usize, text_color: usize) -> Option<usize> {
    let (code, calls) = body(index, builder);
    // It does so whatever the color.
    if code
        .iter()
        .any(|one| one.flow_control() == FlowControl::ConditionalBranch)
    {
        return None;
    }
    let [converts, writes] = calls[..] else {
        return None;
    };
    let mut given = false;
    trace(&index.code(builder), |one, held| {
        given |=
            index.callee(one) == Some(converts) && held.argument(1) == Some(Value::Argument(1, 0));
    });
    let own = index.function(writes)?;
    if own.len() > 0x100 {
        return None;
    }
    let code = index.code(writes);
    let written = code.iter().any(|one| {
        one.op_count() > 1
            && one.op0_kind() == OpKind::Memory
            && one.memory_base() != Register::RSP
            && one.memory_displacement64() as usize == text_color
    });
    let style = index.calls(writes).first()?.1;
    (given && written).then_some(style)
}

/// The table of methods of a view that `code` refers to.
fn methods(index: &Index, code: &[Instruction]) -> Option<usize> {
    code.iter()
        .filter(|one| one.mnemonic() == Mnemonic::Lea && one.is_ip_rel_memory_operand())
        .map(|one| one.ip_rel_memory_address() as usize)
        .find(|methods| {
            DRAW.iter().all(|at| {
                let draw = index.image.word(methods + at);
                draw.is_some_and(|draw| index.image.is_code(draw))
            })
        })
}

/// The view that the hook in source `file` boxes with its message's id.
fn view(index: &Index, file: &str) -> Result<View, String> {
    let hook = one(index.naming(file), file)?;
    let boxed = index.calls(hook).into_iter().find_map(|(_, boxes)| {
        let code = index.code(boxes);
        // Another function may be there to only move it to the heap.
        let methods = methods(index, &code).or_else(|| {
            let mut calls = index.calls(boxes).into_iter();
            calls.find_map(|(_, moves)| {
                const SHORT: usize = 0x80;
                let short = index.function(moves)?.len() < SHORT;
                short.then(|| methods(index, &index.code(moves))).flatten()
            })
        })?;
        let size = index.image.word(methods + 8)?;
        // Its first argument is the id. The view is put together elsewhere, on the
        // stack or not, but not by way of the stack pointer.
        let mut message = None;
        trace(&code, |one, held| {
            if one.mnemonic() == Mnemonic::Mov
                && one.op0_kind() == OpKind::Memory
                && one.op1_kind() == OpKind::Register
                && one.op1_register().size() == 8
                && held.get(one.op1_register()) == Some(Value::Argument(0, 0))
                && one.memory_base() != Register::RSP
            {
                let at = one.memory_displacement64() as usize;
                if at > 0 && at + 8 <= size {
                    message = message.or(Some(at));
                }
            }
        });
        Some(View {
            methods,
            message: message?,
        })
    });
    boxed.ok_or_else(|| format!("{file} boxes no view"))
}
