//! A program's mapped segments, taken from the running process or, to try
//! lookups without running it, rebuilt from its file.
use std::{io, path::Path};

const LOAD: u32 = 1;
const DYNAMIC: u32 = 2;
const EH_FRAME_HDR: u32 = 0x6474_e550;
const EXECUTE: u32 = 1;
const WRITE: u32 = 2;
const NOTE: u32 = 4;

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

pub struct Image {
    /// What the program's own addresses are offset by.
    pub base: usize,
    pub segments: Vec<Segment>,
    /// The `.eh_frame_hdr` section.
    pub unwind: Option<usize>,
    /// The program's GNU build ID, if present.
    pub build_id: Option<String>,
}

/// One program header, as far as it is used.
struct Header {
    kind: u32,
    flags: u32,
    offset: usize,
    addr: usize,
    file_size: usize,
    memory_size: usize,
}

/// What tells this build of the program from all others, and the same for WaveyCord. The
/// linker makes these of all that is in a build.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub fn build_ids() -> Option<[String; 2]> {
    unsafe extern "C" fn each(
        info: *mut libc::dl_phdr_info,
        _size: usize,
        out: *mut std::ffi::c_void,
    ) -> i32 {
        // SAFETY: the loader's live record, and the ids passed below.
        let (info, ids) = unsafe { (&*info, &mut *out.cast::<[Option<String>; 2]>()) };
        let headers = unsafe { std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum.into()) };
        let base = info.dlpi_addr as usize;
        let own = (build_ids as fn() -> Option<[String; 2]>) as usize;
        let ours = headers.iter().any(|header| {
            let start = base + header.p_vaddr as usize;
            header.p_type == LOAD && (start..start + header.p_memsz as usize).contains(&own)
        });
        let first = ids[0].is_none();
        if first || ours {
            let id = headers.iter().filter(|header| header.p_type == NOTE);
            let id = id.filter_map(|header| {
                let start = (base + header.p_vaddr as usize) as *const u8;
                // SAFETY: notes that the loader mapped for good.
                build_id(unsafe { std::slice::from_raw_parts(start, header.p_memsz as usize) })
            });
            // An empty one does not count as one in the end.
            let id = id.into_iter().next().unwrap_or_default();
            if first {
                ids[0] = Some(id.clone());
            }
            if ours {
                ids[1] = Some(id);
            }
        }
        0
    }
    let mut ids = [None::<String>, None];
    // SAFETY: `each` only uses `ids` during this call.
    unsafe { libc::dl_iterate_phdr(Some(each), (&raw mut ids).cast()) };
    let [Some(program), Some(own)] = ids else {
        return None;
    };
    (!program.is_empty() && !own.is_empty()).then_some([program, own])
}

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
pub fn build_ids() -> Option<[String; 2]> {
    None
}

/// The build id among `notes`, each of which has the lengths of its name and of what it says,
/// a kind, and then both of these, padded.
fn build_id(mut notes: &[u8]) -> Option<String> {
    const KIND: u32 = 3;
    loop {
        let (header, rest) = notes.split_first_chunk::<12>()?;
        let word = |at: usize| u32::from_le_bytes([0, 1, 2, 3].map(|byte| header[at + byte]));
        let (name, says) = (word(0) as usize, word(4) as usize);
        let start = name.next_multiple_of(4);
        if word(8) == KIND && rest.get(..name)? == b"GNU\0" {
            let id = rest.get(start..start + says)?;
            return Some(id.iter().map(|byte| format!("{byte:02x}")).collect());
        }
        notes = rest.get(start + says.next_multiple_of(4)..)?;
    }
}

impl Image {
    /// The running executable.
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    pub fn loaded() -> Result<Self, String> {
        unsafe extern "C" fn first(
            info: *mut libc::dl_phdr_info,
            _size: usize,
            out: *mut std::ffi::c_void,
        ) -> i32 {
            // SAFETY: the loader's live record, and the image passed below.
            let (info, image) = unsafe { (&*info, &mut *out.cast::<Image>()) };
            let base = info.dlpi_addr as usize;
            let headers =
                unsafe { std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum.into()) };
            for header in headers {
                let addr = base + header.p_vaddr as usize;
                if header.p_type == EH_FRAME_HDR {
                    image.unwind = Some(addr);
                }
                if header.p_type == LOAD && header.p_flags & 4 != 0 {
                    // SAFETY: a readable segment the loader mapped for good.
                    let bytes = unsafe {
                        std::slice::from_raw_parts(addr as *const u8, header.p_memsz as usize)
                    };
                    image.segments.push(Segment {
                        addr,
                        bytes,
                        flags: header.p_flags,
                    });
                }
            }
            image.base = base;
            // The executable comes first; stop there.
            1
        }
        let mut image = Self {
            base: 0,
            segments: Vec::new(),
            unwind: None,
            build_id: None,
        };
        // SAFETY: `first` only uses `image` during this call.
        unsafe { libc::dl_iterate_phdr(Some(first), (&raw mut image).cast()) };
        if image.segments.is_empty() {
            return Err("the executable's segments were not found".into());
        }
        image.build_id = build_ids().map(|[discord, _]| discord);
        Ok(image)
    }

    #[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
    pub fn loaded() -> Result<Self, String> {
        Err(super::UNSUPPORTED.into())
    }

    /// The x86-64 ELF at `path`, laid out and relocated as if loaded at zero.
    pub fn open(path: &Path) -> io::Result<Self> {
        let file = std::fs::read(path)?;
        let invalid = || io::Error::other("not an x86-64 ELF this can read");
        if file.get(..6) != Some(b"\x7fELF\x02\x01") {
            return Err(invalid());
        }
        let number = |at: usize, size: usize| -> io::Result<usize> {
            let mut word = [0; 8];
            word[..size].copy_from_slice(file.get(at..at + size).ok_or_else(invalid)?);
            Ok(u64::from_le_bytes(word) as usize)
        };
        let (table, size) = (number(32, 8)?, number(54, 2)?);
        let headers = (0..number(56, 2)?)
            .map(|at| {
                let at = table + at * size;
                Ok(Header {
                    kind: number(at, 4)? as u32,
                    flags: number(at + 4, 4)? as u32,
                    offset: number(at + 8, 8)?,
                    addr: number(at + 16, 8)?,
                    file_size: number(at + 32, 8)?,
                    memory_size: number(at + 40, 8)?,
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        let loads = || headers.iter().filter(|header| header.kind == LOAD);
        let mut mapped = loads()
            .map(|header| {
                let mut bytes = vec![0; header.memory_size];
                let source = file
                    .get(header.offset..header.offset + header.file_size)
                    .ok_or_else(invalid)?;
                bytes
                    .get_mut(..header.file_size)
                    .ok_or_else(invalid)?
                    .copy_from_slice(source);
                Ok((header.addr, bytes, header.flags))
            })
            .collect::<io::Result<Vec<_>>>()?;
        // `R_X86_64_RELATIVE` entries of `DT_RELA`.
        if let Some(dynamic) = headers.iter().find(|header| header.kind == DYNAMIC) {
            let (mut rela, mut length) = (0, 0);
            for at in (dynamic.offset..dynamic.offset + dynamic.file_size).step_by(16) {
                match number(at, 8)? {
                    0 => break,
                    7 => rela = number(at + 8, 8)?,
                    8 => length = number(at + 8, 8)?,
                    _ => {}
                }
            }
            let start = loads()
                .find(|load| (load.addr..load.addr + load.file_size).contains(&rela))
                .map(|load| rela - load.addr + load.offset);
            if let Some(start) = start {
                for at in (start..start + length).step_by(24) {
                    if number(at + 8, 4)? != 8 {
                        continue;
                    }
                    let (place, value) = (number(at, 8)?, number(at + 16, 8)? as u64);
                    if let Some(slot) = mapped.iter_mut().find_map(|(addr, bytes, _)| {
                        let at = place.checked_sub(*addr)?;
                        bytes.get_mut(at..at + 8)
                    }) {
                        slot.copy_from_slice(&value.to_le_bytes());
                    }
                }
            }
        }
        let build_id = headers
            .iter()
            .filter(|header| header.kind == NOTE)
            .find_map(|header| {
                let end = header.offset.checked_add(header.file_size)?;
                let notes = file.get(header.offset..end)?;
                build_id(notes).filter(|id| !id.is_empty())
            });
        Ok(Self {
            base: 0,
            segments: mapped
                .into_iter()
                .map(|(addr, bytes, flags)| Segment {
                    addr,
                    bytes: bytes.leak(),
                    flags,
                })
                .collect(),
            unwind: headers
                .iter()
                .find(|header| header.kind == EH_FRAME_HDR)
                .map(|header| header.addr),
            build_id,
        })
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

    #[cfg(test)]
    pub(crate) fn test(base: usize, addr: usize, len: usize, build_id: Option<&str>) -> Self {
        Self {
            base,
            segments: vec![Segment {
                addr,
                bytes: vec![0; len].leak(),
                flags: EXECUTE,
            }],
            unwind: None,
            build_id: build_id.map(str::to_owned),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_id_is_read_past_other_notes() {
        let note = |kind: u8, says: &[u8]| {
            let mut note = vec![4, 0, 0, 0, says.len() as u8, 0, 0, 0, kind, 0, 0, 0];
            note.extend(b"GNU\0");
            note.extend(says);
            note.resize(note.len().next_multiple_of(4), 0);
            note
        };
        let notes = [note(5, &[1, 2, 3]), note(3, &[0xab, 0x01])].concat();
        assert_eq!(build_id(&notes).as_deref(), Some("ab01"));
        assert_eq!(build_id(&note(5, &[1])), None);
        assert_eq!(build_id(&[]), None);
    }
}
