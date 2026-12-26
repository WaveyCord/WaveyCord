//! What draws the panel of a voice connection, and what has it drawn every second.
use super::node::Nodes;
use crate::engine::{index::Index, one};
use iced_x86::{Instruction, Mnemonic};

#[derive(Clone, Copy, Debug)]
pub struct Voice {
    /// `panel(.., window, cx)`, whose last five are on the stack.
    pub panel: usize,
    /// The call of `child(node, line) -> node` that adds the channel's line, below that of
    /// the status.
    pub line: usize,
    /// `client(window, cx) -> &client`.
    pub client: usize,
    /// `tick(&client, &id, since: u64, bool, window, cx) -> Option<u64>`: how many seconds
    /// ago `since` was, a time in milliseconds. What asks is drawn again when that changes.
    pub tick: usize,
    /// The number of the style of small text in which all is as wide.
    pub mono: u32,
}

pub fn find(index: &Index, nodes: &Nodes) -> Result<Voice, String> {
    let drawn = index.naming("discord-desktop-voice-view/src/voice_panel.rs");
    let mut panels = index.users(b"rtc-panel-anchors");
    panels.retain(|panel| drawn.contains(panel));
    let panel = one(panels, "the voice panel")?;
    let code = index.code(panel);
    let client = code.iter().find_map(|one| index.callee(one));
    let client = client.filter(|&client| index.callers(client).len() > 200);

    let block = one(
        index.users(b"rtc-status-block"),
        "the status of a voice connection",
    )?;
    let code = index.code(block);
    let label = after(index, &code, b"rtc-label-wrapper")
        .ok_or("the lines of a voice connection not found")?;
    // The status goes in first, then the channel.
    let line = label
        .iter()
        .filter(|one| {
            let callee = index.callee(one);
            callee.is_some_and(|callee| nodes.adds_child(index, callee))
        })
        .nth(1)
        .ok_or("the channel of a voice connection not found")?;

    let mut ticks = Vec::new();
    for call in index.users(b"dm-call-duration") {
        let code = index.code(call);
        let next = after(index, &code, b"dm-call-duration");
        ticks.extend(next.and_then(|next| next.iter().take(20).find_map(|one| index.callee(one))));
    }
    Ok(Voice {
        panel,
        line: line.ip() as usize,
        client: client.ok_or("the client of the voice panel not found")?,
        tick: one(ticks, "what counts the seconds of a call")?,
        mono: style(index, b"mono-md/normal", [12.0, 16.0])?,
    })
}

/// What follows the first place in `code` that takes `text`.
fn after<'a>(index: &Index, code: &'a [Instruction], text: &[u8]) -> Option<&'a [Instruction]> {
    let at = code.iter().position(|one| {
        one.mnemonic() == Mnemonic::Lea
            && one.is_ip_rel_memory_operand()
            && index
                .image
                .read(one.ip_rel_memory_address() as usize, text.len())
                == Some(text)
    })?;
    Some(&code[at + 1..])
}

/// The number of the text style `name`, whose text is `sizes` large and tall: how far it is
/// in the table that has them all. Another table only has the names, in another order.
fn style(index: &Index, name: &[u8], sizes: [f32; 2]) -> Result<u32, String> {
    const FIRST: (&[u8], [f32; 2]) = (b"heading-xs/medium", [14.0, 18.0]);
    /// A name, then sizes and weights.
    const SIZE: usize = 0x28;
    const SIZES: usize = 0x10;
    let entries = |name: &[u8], sizes: [f32; 2]| {
        let texts = index.text(name).into_iter();
        let words = texts.flat_map(|text| index.words(text));
        let sized = sizes.map(f32::to_le_bytes).concat();
        let whole = |at: &usize| {
            index.image.word(at + size_of::<usize>()) == Some(name.len())
                && index.image.read(at + SIZES, sized.len()) == Some(&sized[..])
        };
        words.filter(whole).collect::<Vec<_>>()
    };
    let (firsts, wanted) = (entries(FIRST.0, FIRST.1), entries(name, sizes));
    let mut found = Vec::new();
    for at in &wanted {
        let near = firsts.iter().filter_map(|first| at.checked_sub(*first));
        found.extend(near.filter(|far| far % SIZE == 0 && far / SIZE < 0x100));
    }
    Ok((one(found, "a text style")? / SIZE) as u32)
}
