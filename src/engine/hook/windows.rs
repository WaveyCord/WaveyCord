//! How Windows maps and protects memory.
use super::x86::{PAGE, REACH, STEP, overwrite};
use std::ffi::c_void;

/// What memory may be used for, as bits that add up.
pub(super) const READ: i32 = 1;
pub(super) const WRITE: i32 = 2;
pub(super) const EXECUTE: i32 = 4;

/// `PAGE_*` by those bits: without and with reading, then the same with writing, and
/// all four again with executing. Windows has no writing without reading.
const PAGES: [u32; 8] = [0x01, 0x02, 0x04, 0x04, 0x10, 0x20, 0x40, 0x40];
/// `PAGE_WRITECOPY` and `PAGE_EXECUTE_WRITECOPY`: written to, the page becomes this
/// program's own.
const WRITE_COPY: u32 = 0x08;
const EXECUTE_WRITE_COPY: u32 = 0x80;
/// `MEM_COMMIT | MEM_RESERVE`, and `MEM_COMMIT` as the state of a region.
const COMMIT_RESERVE: u32 = 0x3000;
const COMMITTED: u32 = 0x1000;
/// Memory is given out at multiples of this.
const GRANULARITY: usize = 0x1_0000;

/// `MEMORY_BASIC_INFORMATION`.
#[repr(C)]
struct Region {
    base: *mut c_void,
    allocation: *mut c_void,
    allocation_protection: u32,
    partition: u16,
    size: usize,
    state: u32,
    protection: u32,
    kind: u32,
}

unsafe extern "system" {
    fn VirtualAlloc(addr: *mut c_void, size: usize, kind: u32, protection: u32) -> *mut c_void;
    fn VirtualProtect(addr: *mut c_void, size: usize, protection: u32, before: *mut u32) -> i32;
    fn VirtualQuery(addr: *const c_void, region: *mut Region, length: usize) -> usize;
}

/// A writable page near `target`, to be sealed once written.
pub(super) fn page_near(target: usize) -> Result<usize, String> {
    let near = target & !(GRANULARITY - 1);
    for step in (STEP..REACH).step_by(STEP) {
        for hint in [near.checked_sub(step), near.checked_add(step)] {
            let Some(hint) = hint else { continue };
            // SAFETY: asks for unused memory at the hint, and replaces no mapping: where
            // something is, it fails.
            let got = unsafe {
                VirtualAlloc(
                    hint as *mut c_void,
                    PAGE,
                    COMMIT_RESERVE,
                    PAGES[(READ | WRITE) as usize],
                )
            };
            if !got.is_null() {
                return Ok(got.expose_provenance());
            }
        }
    }
    Err("no free memory near the target".into())
}

pub(super) fn protect(start: usize, length: usize, protection: i32) -> Result<(), String> {
    let mut before = 0;
    let to = PAGES[(protection & (READ | WRITE | EXECUTE)) as usize];
    // SAFETY: changes only how mapped pages may be used.
    let changed = unsafe { VirtualProtect(start as *mut c_void, length, to, &mut before) } != 0;
    if !changed {
        return Err(format!(
            "memory protection: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// How the page at `addr` may be used now.
pub(super) fn protection(addr: usize) -> Result<i32, String> {
    let mut region = std::mem::MaybeUninit::<Region>::zeroed();
    // SAFETY: the record is of the size that is told.
    let told = unsafe {
        VirtualQuery(
            addr as *const c_void,
            region.as_mut_ptr(),
            size_of::<Region>(),
        )
    };
    // SAFETY: zeros are a valid one, and what was told is written over them.
    let region = unsafe { region.assume_init() };
    if told == 0 || region.state != COMMITTED {
        return Err(format!("{addr:#x} is not mapped"));
    }
    // Above the lowest byte is how the page is guarded and cached.
    let page = match region.protection & 0xff {
        WRITE_COPY => PAGES[(READ | WRITE) as usize],
        EXECUTE_WRITE_COPY => PAGES[(READ | WRITE | EXECUTE) as usize],
        page => page,
    };
    // The last of two that are the same is the one with reading.
    let bits = PAGES.iter().rposition(|&known| known == page);
    bits.map(|bits| bits as i32)
        .ok_or_else(|| format!("{addr:#x} is protected in a way that is not known"))
}

/// Changes the byte at `at`, which is `from`, to `to`.
///
/// # Safety
/// The program runs well with either, and no other thread is running it.
pub unsafe fn byte(at: usize, from: u8, to: u8) -> Result<(), String> {
    // SAFETY: the caller's word that this is mapped code.
    if unsafe { (at as *const u8).read_volatile() } != from {
        return Err(format!("the byte at {at:#x} is another one"));
    }
    // SAFETY: forwarded from the caller.
    unsafe { overwrite(at, &[to]) }
}
