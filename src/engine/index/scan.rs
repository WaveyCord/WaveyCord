//! Unwind table parsing, instruction decoding, and cross-reference scanning for [`super::Index`].
use super::Refs;
use crate::engine::image::{Image, Segment};
use iced_x86::{Decoder, DecoderOptions, FlowControl, Instruction, OpKind, Register};
use std::ops::Range;

/// The aligned words of `segment`, each with where it is.
pub(super) fn words(segment: &Segment) -> impl Iterator<Item = (usize, usize)> + '_ {
    let skip = segment.addr.wrapping_neg() % 8;
    let (words, _) = segment.bytes[skip.min(segment.bytes.len())..].as_chunks::<8>();
    let words = words.iter().map(|word| usize::from_le_bytes(*word));
    words
        .enumerate()
        .map(move |(at, word)| (segment.addr + skip + at * 8, word))
}

/// Every word of data that points into the program, as [`Refs`].
pub(super) fn held(image: &Image) -> Refs {
    let segments = image.segments.iter();
    let end = segments.map(|it| it.addr + it.bytes.len()).max();
    let range = image.base..end.unwrap_or(image.base);
    let data = image.segments.iter().filter(|it| !it.executable());
    let pointers = data
        .flat_map(words)
        .filter(|(_, word)| range.contains(word) && image.segment(*word).is_some());
    let offset = |at: usize| (at - image.base) as u32;
    let mut pointers = pointers
        .map(|(at, word)| (offset(word), offset(at)))
        .collect::<Refs>();
    pointers.sort_unstable();
    pointers
}

/// The functions in the sorted table of `.eh_frame_hdr`, with the length each
/// one's frame description gives.
pub(super) fn functions(image: &Image) -> Option<Vec<(u32, u32)>> {
    /// Signed words relative to their own place, and to the table's start.
    const PCREL_SDATA4: u8 = 0x1b;
    const DATAREL_SDATA4: u8 = 0x3b;
    const UDATA4: u8 = 0x03;
    let header = image.unwind?;
    if image.read(header, 4)? != [1, PCREL_SDATA4, UDATA4, DATAREL_SDATA4] {
        return None;
    }
    let int = |at: usize| {
        let bytes = image.read(at, 4)?;
        Some(i32::from_le_bytes(bytes.try_into().ok()?))
    };
    let count = usize::try_from(int(header + 8)?).ok()?;
    let table = image.read(header + 12, count.checked_mul(8)?)?;
    let relative = |at: usize, by: i32| at.wrapping_add_signed(by as isize);
    table
        .as_chunks::<8>()
        .0
        .iter()
        .map(|entry| {
            let (start, frame) = entry.split_at(4);
            let start = relative(header, i32::from_le_bytes(start.try_into().ok()?));
            let frame = relative(header, i32::from_le_bytes(frame.try_into().ok()?));
            // Length, CIE pointer, then start and size.
            if relative(frame + 8, int(frame + 8)?) != start {
                return None;
            }
            let size = usize::try_from(int(frame + 12)?).ok()?;
            let start = u32::try_from(start.checked_sub(image.base)?).ok()?;
            Some((start, start.checked_add(u32::try_from(size).ok()?)?))
        })
        .collect()
}

/// The instructions in `range`, which is code of `image`.
pub(in crate::engine) fn decode(image: &Image, range: Range<usize>) -> Option<Decoder<'static>> {
    let bytes = image.read(range.start, range.len())?;
    Some(Decoder::with_ip(
        64,
        bytes,
        range.start as u64,
        DecoderOptions::NONE,
    ))
}

pub(super) fn scan(image: &Image, functions: &[(u32, u32)]) -> (Refs, Refs) {
    let (mut calls, mut addresses) = (Vec::new(), Vec::new());
    let mut instruction = Instruction::default();
    let offset = |addr: u64| u32::try_from((addr as usize).checked_sub(image.base)?).ok();
    for &(start, end) in functions {
        let range = image.base + start as usize..image.base + end as usize;
        let Some(mut decoder) = decode(image, range) else {
            continue;
        };
        while decoder.can_decode() {
            decoder.decode_out(&mut instruction);
            let site = (instruction.ip() as usize - image.base) as u32;
            if instruction.op_count() > 0
                && instruction.op0_kind() == OpKind::NearBranch64
                && matches!(
                    instruction.flow_control(),
                    FlowControl::Call
                        | FlowControl::UnconditionalBranch
                        | FlowControl::ConditionalBranch
                )
                && let Some(target) = offset(instruction.near_branch_target())
                && (instruction.flow_control() == FlowControl::Call
                    || !(start..end).contains(&target))
            {
                calls.push((target, site));
            } else if matches!(
                instruction.flow_control(),
                FlowControl::IndirectCall | FlowControl::IndirectBranch
            ) && instruction.is_ip_rel_memory_operand()
            {
                let slot = instruction.ip_rel_memory_address() as usize;
                if image.segment(slot).is_some_and(Segment::writable)
                    && let Some(target) = image.word(slot)
                    && image.is_code(target)
                    && let Some(target) = offset(target as u64)
                {
                    calls.push((target, site));
                }
            }
            if instruction.memory_base() == Register::RIP
                && let Some(target) = offset(instruction.ip_rel_memory_address())
            {
                addresses.push((target, site));
            }
        }
    }
    (calls, addresses)
}
