//! A program's mapped segments, taken from the running process or, to try
//! lookups without running it, rebuilt from its file.
mod elf;
mod macho;
mod pe;
pub use elf::build_ids;

use std::{io, path::Path};

/// A segment's `flags`, as ELF has them.
const EXECUTE: u32 = 1;
const WRITE: u32 = 2;

pub struct Segment {
    pub addr: usize,
    pub bytes: &'static [u8],
    flags: u32,
}

impl Segment {
    pub fn executable(&self) -> bool {
        self.flags & EXECUTE != 0
    }

    pub fn writable(&self) -> bool {
        self.flags & WRITE != 0
    }
}

/// What tells where the program's functions are.
pub enum Bounds {
    /// The `.eh_frame_hdr` section.
    EhFrameHdr(usize),
    /// Where each function starts, in order. One ends where the next starts, or with
    /// its segment.
    Starts(Vec<usize>),
    /// Where each function starts and ends, in order.
    Ranges(Vec<(usize, usize)>),
    /// The program says nothing of it.
    Unknown,
}

pub struct Image {
    /// Where the program starts. Addresses within it are kept as offsets from here.
    pub base: usize,
    pub segments: Vec<Segment>,
    pub bounds: Bounds,
}

impl Image {
    #[cfg(not(all(
        any(target_os = "linux", target_os = "macos", target_os = "windows"),
        target_arch = "x86_64"
    )))]
    pub fn loaded() -> Result<Self, String> {
        Err(super::UNSUPPORTED.into())
    }

    /// The x86-64 program at `path`, an ELF, a PE or a Mach-O, laid out and relocated as
    /// if loaded where it asks to be. Of a universal Mach-O the x86-64 part is read.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = std::fs::read(path)?;
        if file.starts_with(b"\x7fELF") {
            Self::elf(&file)
        } else if file.starts_with(b"MZ") {
            // Kept for good: most sections are read where the file has them.
            Self::pe(file.leak())
        } else {
            Self::macho(&file)
        }
    }

    pub fn segment(&self, addr: usize) -> Option<&Segment> {
        self.segments
            .iter()
            .find(|segment| addr.wrapping_sub(segment.addr) < segment.bytes.len())
    }

    /// `length` bytes at `addr`, if one segment holds them all.
    pub fn read(&self, addr: usize, length: usize) -> Option<&'static [u8]> {
        let segment = self.segment(addr)?;
        let at = addr - segment.addr;
        segment.bytes.get(at..at.checked_add(length)?)
    }

    pub fn word(&self, addr: usize) -> Option<usize> {
        let bytes = self.read(addr, 8)?;
        Some(usize::from_le_bytes(bytes.try_into().ok()?))
    }

    pub fn is_code(&self, addr: usize) -> bool {
        self.segment(addr).is_some_and(Segment::executable)
    }
}
