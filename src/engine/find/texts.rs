//! A chat row's text: what adds it to the row, what draws it once it is parsed, and
//! what copies a parsed text. Also the buttons over a hovered row.
use super::{
    calling, content,
    edited::{self, Clicks},
    message::Messages,
    only_calling,
};
use crate::engine::{index::Index, one};
use iced_x86::{FlowControl, Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Texts {
    /// The call of `draw(&text, id, &settings, &font, after, before, size, 0) -> node`
    /// for a row's own text. The two nodes go around it and may be null.
    pub draw: usize,
    /// Whether the node before is given as a [`Placed`], in newer versions.
    pub placed: bool,
    /// The call of `child(parent, node) -> parent` that then adds it to the row.
    pub child: usize,
    /// `label(&about, &about, &settings) -> node`, Discord's "(edited)", which takes
    /// both `String`s of what it says when hovered.
    pub label: usize,
    /// `opacity(node, f32) -> node`.
    pub opacity: usize,
    /// `clone(out, &blocks)` of the `Vec` that a parsed text is, and what drops one.
    pub clone: usize,
    pub drop: usize,
    /// `buttons(..) -> node`, those over a hovered row.
    pub buttons: usize,
    /// `free(&node)`.
    pub free: usize,
    /// How to have the label take clicks.
    pub clicks: Option<Clicks>,
}

/// A parsed text: a `Vec` of blocks, then two flags.
pub const TEXT: usize = 0x20;

pub fn find(index: &Index, messages: &Messages) -> Result<Texts, String> {
    let emojis = content::emojis(index)?;
    let body = emojis.body;
    let callees = |function: usize| {
        let calls = index.calls(function).into_iter();
        calls.map(|(_, callee)| callee).collect::<BTreeSet<_>>()
    };
    let of_body = callees(body);

    // The body has the text added by a function of its own, by way of another that it
    // calls for each of its two layouts. Forwarded texts and AutoMod's have but one.
    let near = calling(index, emojis.rows.renderer)
        .into_iter()
        .flat_map(|function| calling(index, function))
        .collect::<BTreeSet<_>>();
    let mut found = Vec::new();
    for &step in of_body
        .iter()
        .filter(|&&each| only_calling(index, each, body) && index.callers(each).len() == 2)
    {
        for add in callees(step) {
            if only_calling(index, add, step) {
                let draws = callees(add)
                    .intersection(&near)
                    .copied()
                    .collect::<Vec<_>>();
                found.extend(draws.into_iter().map(|draw| (add, draw)));
            }
        }
    }
    let (add, draw) = one(found, "what adds a row's text")?;
    let code = index.code(add);
    let sites = index.calls(add);
    let sites = sites.iter().filter(|call| call.1 == draw);
    let site = one(
        sites.map(|call| call.0).collect(),
        "where a row draws its text",
    )?;

    // It ends by having the row's own callback finish the node, and adds that.
    let after = code.partition_point(|one| (one.ip() as usize) <= site);
    let finish = code[after..]
        .iter()
        .position(|one| one.flow_control() == FlowControl::IndirectCall);
    let finish = after + finish.ok_or("what finishes a row's text not found")?;
    let child = code[finish..]
        .iter()
        .take(8)
        .find(|one| index.callee(one).is_some());
    let child = child.ok_or("where a row's text is added not found")?.ip() as usize;

    // Without a text, it only lets go of the nodes that it was given to go around it.
    let free = code.windows(4).filter_map(|some| {
        let given = some[0].mnemonic() == Mnemonic::Cmp
            && some[0].op0_kind() == OpKind::Memory
            && some[0].try_immediate(1).is_ok_and(|none| none == 0)
            && some[2].mnemonic() == Mnemonic::Lea
            && some[2].op0_register() == Register::RDI
            && some[2].memory_base() == some[0].memory_base()
            && some[2].memory_displacement64() == some[0].memory_displacement64();
        given.then(|| index.callee(&some[3])).flatten()
    });
    let small =
        |function: usize, most: usize| index.function(function).is_some_and(|own| own.len() < most);
    let opacity = callees(add)
        .into_iter()
        .filter(|&each| small(each, 0x80) && sets_opacity(&index.code(each)));
    let label = of_body
        .iter()
        .copied()
        .filter(|&each| small(each, 0x100) && index.code(each).iter().any(takes_label));
    let frames = index.users(b"hover-bar-frame");
    let buttons = of_body.iter().copied().filter(|&each| {
        small(each, 0x100)
            && callees(each)
                .into_iter()
                .any(|inner| frames.iter().any(|frame| callees(inner).contains(frame)))
    });
    let (clone, drop) = copies(index, draw)?;
    Ok(Texts {
        draw: site,
        placed: placed(&code, site),
        child,
        label: one(label.collect(), "the edited label")?,
        opacity: one(opacity.collect(), "what makes a node see-through")?,
        clone,
        drop,
        buttons: one(buttons.collect(), "a row's buttons")?,
        free: one(free.collect(), "what frees a node")?,
        clicks: edited::find(index, messages)
            .inspect_err(|error| eprintln!("[waveycord] \"(edited)\" takes no clicks: {error}"))
            .ok(),
    })
}

/// A node and the size of the text it goes before, or which way there is none.
#[repr(C)]
pub struct Placed {
    pub kind: u32,
    pub node: usize,
    pub size: f32,
}

impl Placed {
    pub const NOTHING: &Self = &Self {
        kind: 2,
        node: 0,
        size: 0.0,
    };
}

/// Whether the call at `site` gives the address of something on the stack as its last
/// argument in a register, rather than a node.
fn placed(code: &[Instruction], site: usize) -> bool {
    let at = code.partition_point(|one| (one.ip() as usize) < site);
    let sets = |one: &&Instruction| {
        one.op0_kind() == OpKind::Register && one.op0_register().full_register() == Register::R9
    };
    code[..at]
        .iter()
        .rev()
        .find(sets)
        .is_some_and(|one| one.mnemonic() == Mnemonic::Lea)
}

/// What clones the blocks of the text that `draw` takes, and what drops them.
fn copies(index: &Index, draw: usize) -> Result<(usize, usize), String> {
    /// The two counts, then the text.
    const SHARED: u32 = 0x10 + TEXT as u32;
    let code = index.code(draw);
    let sizes = code
        .iter()
        .filter(|one| one.mnemonic() == Mnemonic::Imul && one.op_count() == 3);
    let sizes = sizes
        .map(|one| one.immediate32())
        .filter(|size| *size > 0x40);
    let block = one(sizes.collect(), "how large a block of text is")?;
    // One that shares a text is what tells the clone of a text from that of another
    // `Vec` of things as large: it takes what the clone gives, and `draw` what it gives.
    let mut found = Vec::new();
    for drawer in calling(index, draw) {
        for (_, share) in index.calls(drawer) {
            let own = index.code(share);
            let allocates = |size: u32| {
                own.iter().any(|one| {
                    one.op0_register() == Register::EDI
                        && one.op1_kind() == OpKind::Immediate32
                        && one.immediate32() == size
                })
            };
            if own.len() > 0x40 || !allocates(SHARED) {
                continue;
            }
            let dropped = index.calls(share).into_iter().map(|call| call.1);
            let dropped = dropped.filter(|&each| sized(&index.code(each), block));
            for drop in dropped.collect::<Vec<_>>() {
                let slice = index.calls(drop).first().map(|call| call.1);
                let drops = |callee: usize| {
                    callee == drop
                        || (slice.is_some()
                            && sized(&index.code(callee), block)
                            && index.calls(callee).first().map(|call| call.1) == slice)
                };
                for user in calling(index, share) {
                    let calls = index.calls(user);
                    let clones = calls.windows(2).filter(|two| {
                        two[1].1 == share
                            && index.calls(two[0].1).iter().any(|call| drops(call.1))
                            && sized(&index.code(two[0].1), block)
                    });
                    found.extend(clones.map(|two| (two[0].1, drop)));
                }
            }
        }
    }
    one(found, "what copies a parsed text")
}

/// Whether `code` gives `size` as an argument or steps by it.
fn sized(code: &[Instruction], size: u32) -> bool {
    code.iter().any(|one| {
        one.op_count() > 1
            && one.op0_kind() == OpKind::Register
            && (1..one.op_count())
                .any(|at| one.op_kind(at) == OpKind::Immediate32 && one.immediate32() == size)
    })
}

/// Whether `code` writes `Some` of an `f32` to a node.
fn sets_opacity(code: &[Instruction]) -> bool {
    let stores = code.iter().filter(|one| {
        one.op0_kind() == OpKind::Memory
            && one.memory_base() == Register::RAX
            && one.memory_displacement64() > 0
    });
    let stores = stores.collect::<Vec<_>>();
    let [some, value] = stores[..] else {
        return false;
    };
    some.mnemonic() == Mnemonic::Mov
        && some.try_immediate(1).is_ok_and(|one| one == 1)
        && value.mnemonic() == Mnemonic::Movss
        && value.memory_displacement64() == some.memory_displacement64() + 4
}

/// Whether `one` looks at how a text of its third argument, the settings, is kept.
fn takes_label(one: &Instruction) -> bool {
    /// The tag of a `SharedString` that is counted.
    const COUNTED: u64 = 0x19;
    one.mnemonic() == Mnemonic::Cmp
        && one.op0_kind() == OpKind::Memory
        && one.memory_base() == Register::RDX
        && one.memory_displacement64() > 0x100
        && one.try_immediate(1).is_ok_and(|tag| tag == COUNTED)
}
