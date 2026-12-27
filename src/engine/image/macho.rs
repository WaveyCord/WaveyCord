//! macOS programs: 64-bit Mach-O, alone or in a universal file.
mod fixups;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod loaded;
#[cfg(test)]
mod tests;

use super::{Bounds, EXECUTE, Image, Segment, WRITE};
use std::io;

const MAGIC: u32 = 0xfeed_facf;
/// Universal files are big-endian, with 32- or 64-bit entries.
const FAT: u32 = 0xcafe_babe;
const FAT_64: u32 = 0xcafe_babf;
const X86_64: u32 = 0x0100_0007;
const HEADER: usize = 32;
const SEGMENT_64: u32 = 0x19;
const FUNCTION_STARTS: u32 = 0x26;
const CHAINED_FIXUPS: u32 = 0x8000_0034;
/// Section attributes: all, or some of it, is instructions.
const INSTRUCTIONS: u32 = 0x8000_0400;
/// The most memory a segment may ask for, as offsets into it are kept in 32 bits.
const MOST: usize = 1 << 31;

/// What the load commands say, as far as it is used.
struct Layout {
    /// Where the header asks to be: the start of the segment that holds it.
    base: usize,
    segments: Vec<Mapping>,
    /// Offset and size in the file.
    function_starts: Option<(usize, usize)>,
    fixups: Option<(usize, usize)>,
}

struct Mapping {
    name: [u8; 16],
    addr: usize,
    size: usize,
    offset: usize,
    file_size: usize,
    protection: u32,
    sections: Vec<Section>,
}

struct Section {
    addr: usize,
    size: usize,
    code: bool,
}

impl Mapping {
    /// Not `__PAGEZERO`, which is nothing, nor `__LINKEDIT`, which is the linker's.
    fn kept(&self) -> bool {
        self.protection != 0 && !self.name.starts_with(b"__LINKEDIT\0")
    }

    /// Its sections as segments, `memory` being all of it. Code and text share a
    /// segment here, so they are told apart by section.
    fn segments<'a>(
        &'a self,
        memory: impl Fn(&Section) -> Option<&'static [u8]> + 'a,
    ) -> impl Iterator<Item = io::Result<Segment>> + 'a {
        let writable = if self.protection & 2 != 0 { WRITE } else { 0 };
        let executable = self.protection & 4 != 0;
        self.sections.iter().map(move |section| {
            let code = executable && section.code;
            Ok(Segment {
                addr: section.addr,
                bytes: memory(section).ok_or_else(invalid)?,
                flags: writable | if code { EXECUTE } else { 0 },
            })
        })
    }
}

impl Image {
    /// The x86-64 Mach-O in `file`.
    pub(super) fn macho(file: &[u8]) -> io::Result<Self> {
        let file = x86_64(file)?;
        let layout = layout(file)?;
        let mut mapped = layout
            .segments
            .iter()
            .map(|segment| {
                if !segment.kept() {
                    return Ok(Vec::new());
                }
                if segment.size > MOST || segment.file_size > segment.size {
                    return Err(invalid());
                }
                let mut memory = vec![0; segment.size];
                let source = region(file, segment.offset, segment.file_size)?;
                memory[..segment.file_size].copy_from_slice(source);
                Ok(memory)
            })
            .collect::<io::Result<Vec<_>>>()?;
        if let Some((offset, size)) = layout.fixups {
            fixups::apply(region(file, offset, size)?, &layout, &mut mapped)?;
        }
        let mut segments = Vec::new();
        for (segment, memory) in layout.segments.iter().zip(mapped) {
            if !segment.kept() {
                continue;
            }
            let memory: &'static [u8] = memory.leak();
            let part = |section: &Section| {
                let at = section.addr.checked_sub(segment.addr)?;
                memory.get(at..at.checked_add(section.size)?)
            };
            for part in segment.segments(part) {
                segments.push(part?);
            }
        }
        let bounds = match layout.function_starts {
            Some((offset, size)) => starts(region(file, offset, size)?, layout.base)?,
            None => Bounds::Unknown,
        };
        Ok(Self {
            base: layout.base,
            segments,
            bounds,
        })
    }
}

/// The x86-64 program in `file`, which may hold several.
fn x86_64(file: &[u8]) -> io::Result<&[u8]> {
    let other = || io::Error::other("not an x86-64 ELF or Mach-O this can read");
    let big = |at: usize| region(file, at, 4).map(|b| u32::from_be_bytes(b.try_into().unwrap()));
    let part = match big(0).map_err(|_| other())? {
        magic @ (FAT | FAT_64) => {
            let wide = magic == FAT_64;
            let entry = if wide { 32 } else { 20 };
            let count = big(4)? as usize;
            let at = (0..count.min(32))
                .map(|at| 8 + at * entry)
                .find(|&at| big(at).is_ok_and(|kind| kind == X86_64))
                .ok_or_else(|| {
                    io::Error::other("this universal program has no x86-64 part to read")
                })?;
            let (offset, size) = if wide {
                let wide = |at| {
                    Ok::<_, io::Error>(
                        (u64::from(big(at)?) << 32 | u64::from(big(at + 4)?)) as usize,
                    )
                };
                (wide(at + 8)?, wide(at + 16)?)
            } else {
                (big(at + 8)? as usize, big(at + 12)? as usize)
            };
            region(file, offset, size)?
        }
        _ => file,
    };
    if number(part, 0, 4).ok() != Some(MAGIC as usize) {
        return Err(other());
    }
    if number(part, 4, 4)? != X86_64 as usize {
        return Err(io::Error::other(
            "this Mach-O is not x86-64, which is all that can be read yet",
        ));
    }
    Ok(part)
}

/// Reads the load commands of `file`, which starts with the header.
fn layout(file: &[u8]) -> io::Result<Layout> {
    let mut layout = Layout {
        base: 0,
        segments: Vec::new(),
        function_starts: None,
        fixups: None,
    };
    let mut base = None;
    let mut at = HEADER;
    for _ in 0..number(file, 16, 4)? {
        let (kind, size) = (number(file, at, 4)? as u32, number(file, at + 4, 4)?);
        if size < 8 {
            return Err(invalid());
        }
        let command = region(file, at, size)?;
        let pair = || Ok::<_, io::Error>((number(command, 8, 4)?, number(command, 12, 4)?));
        match kind {
            SEGMENT_64 => {
                let segment = segment(command)?;
                if segment.offset == 0 && segment.file_size > 0 {
                    base = Some(segment.addr);
                }
                layout.segments.push(segment);
            }
            FUNCTION_STARTS => layout.function_starts = Some(pair()?),
            CHAINED_FIXUPS => layout.fixups = Some(pair()?),
            _ => {}
        }
        at += size;
    }
    layout.base = base.ok_or_else(invalid)?;
    Ok(layout)
}

fn segment(command: &[u8]) -> io::Result<Mapping> {
    let name = |at| region(command, at, 16).map(|b| <[u8; 16]>::try_from(b).unwrap());
    let sections = (0..number(command, 64, 4)?)
        .map(|at| {
            let section = region(command, 72 + at * 80, 80)?;
            Ok(Section {
                addr: number(section, 32, 8)?,
                size: number(section, 40, 8)?,
                code: number(section, 64, 4)? as u32 & INSTRUCTIONS != 0,
            })
        })
        .collect::<io::Result<Vec<_>>>()?;
    Ok(Mapping {
        name: name(8)?,
        addr: number(command, 24, 8)?,
        size: number(command, 32, 8)?,
        offset: number(command, 40, 8)?,
        file_size: number(command, 48, 8)?,
        protection: number(command, 60, 4)? as u32,
        sections,
    })
}

/// `LC_FUNCTION_STARTS`: the distance from each start to the next as ULEB128, the
/// first one from `base`, and a zero to end.
fn starts(data: &[u8], base: usize) -> io::Result<Bounds> {
    let (mut found, mut at) = (Vec::new(), base);
    let (mut delta, mut shift) = (0u64, 0);
    for &byte in data {
        if shift >= 64 {
            return Err(invalid());
        }
        delta |= u64::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 != 0 {
            continue;
        }
        if delta == 0 {
            break;
        }
        at = at.checked_add(delta as usize).ok_or_else(invalid)?;
        found.push(at);
        (delta, shift) = (0, 0);
    }
    Ok(if found.is_empty() {
        Bounds::Unknown
    } else {
        Bounds::Starts(found)
    })
}

fn invalid() -> io::Error {
    io::Error::other("invalid or truncated Mach-O data")
}

fn region(bytes: &[u8], offset: usize, size: usize) -> io::Result<&[u8]> {
    bytes
        .get(offset..offset.checked_add(size).ok_or_else(invalid)?)
        .ok_or_else(invalid)
}

/// The little-endian number of `size` bytes at `offset`.
fn number(bytes: &[u8], offset: usize, size: usize) -> io::Result<usize> {
    let mut value = [0; 8];
    value[..size].copy_from_slice(region(bytes, offset, size)?);
    Ok(u64::from_le_bytes(value) as usize)
}
