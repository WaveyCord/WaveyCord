//! Windows programs: PE32+, for x86-64.
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod loaded;
#[cfg(test)]
mod tests;

use super::{Bounds, EXECUTE, Image, Segment, WRITE};
use std::io;

/// `IMAGE_FILE_MACHINE_AMD64`.
const AMD64: usize = 0x8664;
/// What the optional header of a 64-bit program starts with.
const PE32_PLUS: usize = 0x20b;
/// Section characteristics: gone once loaded, and what its memory may be used for.
const DISCARDABLE: u32 = 0x0200_0000;
const EXECUTABLE: u32 = 0x2000_0000;
const READABLE: u32 = 0x4000_0000;
const WRITABLE: u32 = 0x8000_0000;
/// Which data directory names the table of functions, `.pdata`.
const FUNCTIONS: usize = 3;
/// One entry of that table: where a function starts, ends, and how it is unwound.
const ENTRY: usize = 12;
/// In the unwind information's first byte: this part belongs to an earlier entry.
const CHAINED: u8 = 4 << 3;
/// The most memory a section may ask for, as offsets into it are kept in 32 bits.
const MOST: usize = 1 << 31;

/// What the headers say, as far as it is used.
struct Layout {
    /// Where the program asks to be loaded.
    base: usize,
    /// How long the headers are, in the file and in memory.
    headers: usize,
    sections: Vec<Section>,
    /// Where the table of functions is from the base, and its size.
    functions: Option<(usize, usize)>,
}

struct Section {
    /// From the base.
    addr: usize,
    size: usize,
    /// In the file.
    offset: usize,
    file_size: usize,
    characteristics: u32,
}

fn invalid() -> io::Error {
    io::Error::other("not an x86-64 PE this can read")
}

/// The little-endian number of `size` bytes at `at`.
fn number(bytes: &[u8], at: usize, size: usize) -> io::Result<usize> {
    let mut word = [0; 8];
    let end = at.checked_add(size).ok_or_else(invalid)?;
    word[..size].copy_from_slice(bytes.get(at..end).ok_or_else(invalid)?);
    Ok(u64::from_le_bytes(word) as usize)
}

impl Section {
    /// Mapped for good, and readable.
    fn kept(&self) -> bool {
        self.size != 0
            && self.characteristics & READABLE != 0
            && self.characteristics & DISCARDABLE == 0
    }

    fn flags(&self) -> u32 {
        let flag = |characteristic, flag| {
            if self.characteristics & characteristic != 0 {
                flag
            } else {
                0
            }
        };
        flag(EXECUTABLE, EXECUTE) | flag(WRITABLE, WRITE)
    }
}

impl Layout {
    /// Reads the headers, of which `start` holds at least the first ones.
    fn read(start: &[u8]) -> io::Result<Self> {
        if start.get(..2) != Some(b"MZ") {
            return Err(invalid());
        }
        let number = |at: usize, size: usize| number(start, at, size);
        let signature = number(0x3c, 4)?;
        let file = signature.checked_add(4).ok_or_else(invalid)?;
        if start.get(signature..file) != Some(b"PE\0\0") || number(file, 2)? != AMD64 {
            return Err(invalid());
        }
        let optional = file + 20;
        if number(optional, 2)? != PE32_PLUS {
            return Err(invalid());
        }
        let table = optional + number(file + 16, 2)?;
        let directory = optional + 112 + FUNCTIONS * 8;
        let functions = if number(optional + 108, 4)? > FUNCTIONS {
            let (addr, size) = (number(directory, 4)?, number(directory + 4, 4)?);
            (addr != 0 && size != 0).then_some((addr, size))
        } else {
            None
        };
        let sections = (0..number(file + 2, 2)?)
            .map(|index| {
                let at = table + index * 40;
                let (size, file_size) = (number(at + 8, 4)?, number(at + 16, 4)?);
                Ok(Section {
                    addr: number(at + 12, 4)?,
                    // A program that was never linked gives no size in memory.
                    size: if size == 0 { file_size } else { size },
                    offset: number(at + 20, 4)?,
                    file_size,
                    characteristics: number(at + 36, 4)? as u32,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        if sections.iter().any(|section| section.size > MOST) {
            return Err(invalid());
        }
        Ok(Self {
            base: number(optional + 24, 8)?,
            headers: number(optional + 60, 4)?,
            sections,
            functions,
        })
    }

    /// The image whose kept sections `memory` gives, loaded at `base`.
    fn image(
        &self,
        base: usize,
        memory: impl Fn(&Section) -> io::Result<&'static [u8]>,
    ) -> io::Result<Image> {
        let kept = self.sections.iter().filter(|section| section.kept());
        let segments = kept
            .map(|section| {
                Ok(Segment {
                    addr: base.checked_add(section.addr).ok_or_else(invalid)?,
                    bytes: memory(section)?,
                    flags: section.flags(),
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        let mut image = Image {
            base,
            segments,
            bounds: Bounds::Unknown,
        };
        image.bounds = self.bounds(&image);
        Ok(image)
    }

    /// Where the table of functions says each one is. A function in several parts counts
    /// as one where they follow each other, and as one per part where they do not.
    fn bounds(&self, image: &Image) -> Bounds {
        let table = self
            .functions
            .and_then(|(addr, size)| image.read(image.base + addr, size / ENTRY * ENTRY));
        let Some(table) = table else {
            return Bounds::Unknown;
        };
        let int = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().expect("four bytes"));
        let mut ranges = Vec::<(usize, usize)>::with_capacity(table.len() / ENTRY);
        for entry in table.as_chunks::<ENTRY>().0 {
            let (start, end, unwind) = (int(&entry[..4]), int(&entry[4..8]), int(&entry[8..]));
            if start >= end {
                continue;
            }
            let (start, end) = (image.base + start as usize, image.base + end as usize);
            // An odd address names another entry instead, which this is a part of.
            let part = unwind & 1 != 0
                || image
                    .read(image.base + unwind as usize, 1)
                    .is_some_and(|info| info[0] & CHAINED != 0);
            match ranges.last_mut() {
                Some(last) if part && last.1 == start => last.1 = end,
                // The table is sorted, and what is not would not be found in it.
                Some(last) if start < last.1 => {}
                _ => ranges.push((start, end)),
            }
        }
        Bounds::Ranges(ranges)
    }
}

impl Image {
    /// The x86-64 PE in `file`, laid out as if loaded where it asks to be: its pointers
    /// are stored for there, so there is nothing to relocate.
    pub(super) fn pe(file: &'static [u8]) -> io::Result<Self> {
        let layout = Layout::read(file)?;
        layout.image(layout.base, |section| {
            let stored = section.file_size.min(section.size);
            let end = section.offset.checked_add(stored).ok_or_else(invalid)?;
            let stored = file.get(section.offset..end).ok_or_else(invalid)?;
            if stored.len() == section.size {
                return Ok(stored);
            }
            // The rest of it starts out as zeros.
            let mut bytes = vec![0; section.size];
            bytes[..stored.len()].copy_from_slice(stored);
            Ok(&*bytes.leak())
        })
    }
}
