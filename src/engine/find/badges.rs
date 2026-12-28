//! What draws the badges next to someone's name in their profile.
use super::{calling, node::Nodes};
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, OpKind, Register};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Badges {
    /// `draw(out, name, length, _, _, panel, row, app) -> out` of an element, which is
    /// empty for someone without any.
    pub draw: usize,
    /// How far after its `panel` the id of the person is.
    pub person: usize,
    /// `row(name, length, &mut looks, _, _) -> node` of the box and the badges in it.
    pub row: usize,
    /// Where the looks of a row have its badges, a `Vec` of nodes.
    pub badges: usize,
    pub drawing: Drawing,
}

/// What puts a drawing, by the path it is asked for by, in a node.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Drawing {
    /// `make(out, path, length, size: f32) -> out`, before the zoom.
    pub make: usize,
    /// `put(node, &drawing) -> node`.
    pub put: usize,
}

impl Drawing {
    /// Large enough for one.
    pub const SIZE: usize = 0x38;
    /// Whether it has a color, a `u32`, and then the color as `0xRRGGBBAA`.
    pub const COLOR: usize = 0x8;
}

pub fn find(index: &Index, nodes: &Nodes) -> Result<Badges, String> {
    /// The panel keeps both among what it was opened with.
    const NEAR: u64 = 0x200;
    let code = index.code(one(index.users(b"badge-row-target"), "a profile's names")?);
    let named = |text: &'static [u8]| {
        let found = code.iter().enumerate().filter_map(|(at, one)| {
            let names = one.mnemonic() == Mnemonic::Lea
                && one.is_ip_rel_memory_operand()
                && index
                    .image
                    .read(one.ip_rel_memory_address() as usize, text.len())
                    == Some(text);
            // Texts are kept one after the other, so the length tells which this is.
            let long = |one: &Instruction| {
                one.mnemonic() == Mnemonic::Mov
                    && one.try_immediate(1).ok() == Some(text.len() as u64)
            };
            (names && code[at + 1..].iter().take(5).any(long)).then_some(at)
        });
        found.collect::<Vec<_>>()
    };

    // The panel is given right before the row's name is.
    let mut rows = Vec::new();
    for at in named(b"profile-badges") {
        let panel = code[..at]
            .iter()
            .rev()
            .take(4)
            .find(|one| one.mnemonic() == Mnemonic::Lea && one.op0_register() == Register::R9);
        let call = code[at..].iter().take(10).find_map(|one| index.callee(one));
        if let (Some(panel), Some(draw)) = (panel, call) {
            rows.push((draw, panel.memory_displacement64()));
        }
    }
    let (draw, panel) = one(rows, "a profile's badges")?;

    // The person's tag is told from others by the name and their id.
    let mut people = Vec::new();
    for at in named(b"profile-tag") {
        let held = code[..at].iter().rev().take(8).find(|one| {
            one.mnemonic() == Mnemonic::Lea
                && (panel..panel + NEAR).contains(&one.memory_displacement64())
        });
        people.extend(held.map(|held| (held.memory_displacement64() - panel) as usize));
    }
    let (row, badges) = row(index)?;
    Ok(Badges {
        draw,
        person: one(people, "whose profile it is")?,
        row,
        badges,
        drawing: drawing(index, nodes)?,
    })
}

/// The crate that draws a profile's badges has a row of its own, two calls down.
fn row(index: &Index) -> Result<(usize, usize), String> {
    let rows = index.users(b"badges-margin");
    let below = index.naming("nav/profile_badge_row.rs").into_iter();
    let below = below.flat_map(|start| index.calls(start));
    let below = below.flat_map(|(_, callee)| index.calls(callee));
    let found = below.map(|(_, callee)| callee);
    let found = found.filter(|callee| rows.contains(callee)).collect();
    let row = one(found, "the row of a profile's badges")?;

    // It moves the badges out of its looks: how many, then the rest.
    let code = index.code(row);
    let looks = code
        .iter()
        .find(|one| one.mnemonic() == Mnemonic::Mov && one.op1_register() == Register::RDX)
        .map(|one| one.op0_register())
        .ok_or("a badge row has no looks")?;
    let reads = |one: &Instruction, mnemonic, size| {
        one.mnemonic() == mnemonic
            && one.op1_kind() == OpKind::Memory
            && one.memory_base() == looks
            && one.memory_size().size() == size
    };
    let mut found = Vec::new();
    for (at, one) in code.iter().enumerate() {
        if !reads(one, Mnemonic::Mov, 8) {
            continue;
        }
        let near = &code[at + 1..code.len().min(at + 6)];
        let Some(base) = one.memory_displacement64().checked_sub(0x10) else {
            continue;
        };
        let wide = near
            .iter()
            .any(|rest| reads(rest, Mnemonic::Movups, 16) && rest.memory_displacement64() == base);
        let split = near.iter().any(|rest| {
            rest.mnemonic() == Mnemonic::Mov
                && rest.op0_kind() == OpKind::Memory
                && rest.memory_base() == Register::RSI
                && rest.memory_displacement64() == 0x10
        }) && near.windows(2).any(|two| {
            reads(&two[0], Mnemonic::Mov, 8)
                && two[0].memory_displacement64() == base
                && reads(&two[1], Mnemonic::Mov, 8)
                && two[1].memory_displacement64() == base + 8
        });
        if wide || split {
            found.push(base as usize);
        }
    }
    Ok((row, one(found, "the badges in a row")?))
}

fn drawing(index: &Index, nodes: &Nodes) -> Result<Drawing, String> {
    // A new one has no color yet, and the path and size it was given.
    let makes = index.search(0x40..0x60, |code| {
        let stores = |at, size, value| {
            code.iter().any(|one| {
                one.mnemonic() == Mnemonic::Mov
                    && one.op0_kind() == OpKind::Memory
                    && one.memory_displacement64() == at
                    && one.memory_size().size() == size
                    && one.try_immediate(1).ok() == Some(value)
            })
        };
        let sized = code.iter().any(|one| {
            one.mnemonic() == Mnemonic::Movss
                && one.op0_kind() == OpKind::Memory
                && one.memory_displacement64() == 0x28
        });
        sized
            && stores(Drawing::COLOR as u64, 4, 0)
            && stores(0x30, 2, 0)
            && stores(0x32, 1, 2)
            && code.iter().any(|one| one.mnemonic() == Mnemonic::Call)
    });
    let make = one(makes, "what makes a drawing")?;
    // Whatever puts it in a node first moves it to memory of its own.
    let users = calling(index, make).into_iter();
    let users = users.flat_map(|user| index.calls(user));
    let puts = users.map(|(_, callee)| callee).collect::<BTreeSet<_>>();
    let puts = puts.into_iter().filter(|&put| {
        index.function(put).is_some_and(|own| own.len() < 0x180)
            && nodes.takes_over(index, put)
            && index.code(put).iter().any(|one| {
                one.op0_register() == Register::EDI
                    && one.try_immediate(1).ok() == Some(Drawing::SIZE as u64)
            })
    });
    Ok(Drawing {
        make,
        put: one(puts.collect(), "what puts a drawing in a node")?,
    })
}
