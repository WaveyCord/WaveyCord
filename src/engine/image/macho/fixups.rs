//! `LC_DYLD_CHAINED_FIXUPS`: in the file, each pointer holds where it points and
//! how far the next one is, until dyld writes the address. This writes it.
//!
//! Older programs use `LC_DYLD_INFO` instead, whose pointers hold their address in
//! the file already, so those need nothing.
use super::{Layout, invalid, number, region};
use std::io;

/// `DYLD_CHAINED_PTR_64` holds an address, `_OFFSET` an offset from the header.
const ADDRESS: usize = 2;
const OFFSET: usize = 6;
/// A page without pointers.
const NONE: usize = 0xffff;

/// Writes the pointers of `memory`, one buffer for each of `layout`'s segments. What
/// another library provides becomes null.
pub(super) fn apply(data: &[u8], layout: &Layout, memory: &mut [Vec<u8>]) -> io::Result<()> {
    let starts = number(data, 4, 4)?;
    for segment in 0..number(data, starts, 4)? {
        let info = number(data, starts + 4 + segment * 4, 4)?;
        if info == 0 {
            continue;
        }
        let info = starts + info;
        let page = number(data, info + 4, 2)?;
        let format = number(data, info + 6, 2)?;
        if format != ADDRESS && format != OFFSET {
            return Err(io::Error::other(format!(
                "chained fixups of format {format} cannot be read"
            )));
        }
        // Segments are told by their offset from the header, not by their number.
        let addr = layout.base.checked_add(number(data, info + 8, 8)?);
        let at = layout
            .segments
            .iter()
            .position(|one| Some(one.addr) == addr && one.kept())
            .ok_or_else(invalid)?;
        let memory = &mut memory[at];
        for index in 0..number(data, info + 20, 2)? {
            let first = number(data, info + 22 + index * 2, 2)?;
            if first == NONE {
                continue;
            }
            let mut place = index * page + first;
            loop {
                let raw = number(region(memory, place, 8)?, 0, 8)? as u64;
                let target = (raw & 0xf_ffff_ffff) as usize;
                let high = (raw >> 36 & 0xff) << 56;
                let value = if raw >> 63 != 0 {
                    0
                } else if format == OFFSET {
                    layout.base.wrapping_add(target) as u64 | high
                } else {
                    target as u64 | high
                };
                memory[place..place + 8].copy_from_slice(&value.to_le_bytes());
                let next = (raw >> 51 & 0xfff) as usize;
                if next == 0 {
                    break;
                }
                place += next * 4;
            }
        }
    }
    Ok(())
}
