//! What draws the badges next to someone's name in their profile.
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic, Register};

#[derive(Clone, Copy, Debug)]
pub struct Badges {
    /// `draw(out, name, length, _, _, panel, row, app) -> out` of an element, which is
    /// empty for someone without any.
    pub draw: usize,
    /// How far after its `panel` the id of the person is.
    pub person: usize,
}

pub fn find(index: &Index) -> Result<Badges, String> {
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
    Ok(Badges {
        draw,
        person: one(people, "whose profile it is")?,
    })
}
