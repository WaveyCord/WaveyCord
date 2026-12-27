//! How macOS maps and protects memory, by the Mach calls of `<mach/mach_vm.h>`.
//! Only on Intel, where code has no signature per page to break.
use super::x86::{PAGE, REACH, STEP, overwrite};
use std::ffi::c_void;

/// What memory may be used for.
pub(super) const READ: i32 = libc::PROT_READ;
pub(super) const WRITE: i32 = libc::PROT_WRITE;
pub(super) const EXECUTE: i32 = libc::PROT_EXEC;

/// Gives the writer its own copy of the pages, which raises what they may be used
/// for. A program's code may not be written otherwise.
const COPY: i32 = 0x10;
/// `VM_REGION_BASIC_INFO_64`.
const BASIC_INFO: i32 = 9;

/// `vm_region_basic_info_data_64_t`.
#[repr(C, packed(4))]
#[derive(Default)]
struct Region {
    protection: i32,
    max_protection: i32,
    inheritance: u32,
    shared: i32,
    reserved: i32,
    offset: u64,
    behavior: i32,
    user_wired_count: u16,
}

unsafe extern "C" {
    static mach_task_self_: u32;
    fn mach_vm_protect(task: u32, addr: u64, size: u64, set_maximum: i32, to: i32) -> i32;
    fn mach_vm_region(
        task: u32,
        addr: *mut u64,
        size: *mut u64,
        flavor: i32,
        info: *mut i32,
        count: *mut u32,
        object: *mut u32,
    ) -> i32;
}

/// A writable page near `target`.
pub(super) fn page_near(target: usize) -> Result<usize, String> {
    let page = target & !(PAGE - 1);
    for step in (STEP..REACH).step_by(STEP) {
        for hint in [page.checked_add(step), page.checked_sub(step)] {
            let Some(hint) = hint else { continue };
            // SAFETY: a hint only, so no mapping is replaced.
            let got = unsafe {
                libc::mmap(
                    hint as *mut c_void,
                    PAGE,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_PRIVATE | libc::MAP_ANON,
                    -1,
                    0,
                )
            };
            if got == libc::MAP_FAILED {
                continue;
            }
            // The page may come to be anywhere else, so look where it did.
            if got.addr().abs_diff(page) < REACH {
                return Ok(got.expose_provenance());
            }
            // SAFETY: the page just mapped, which nothing knows of.
            unsafe { libc::munmap(got, PAGE) };
        }
    }
    Err("no free memory near the target".into())
}

pub(super) fn protect(start: usize, length: usize, protection: i32) -> Result<(), String> {
    let writable = protection & libc::PROT_WRITE != 0;
    let to = if writable {
        protection | COPY
    } else {
        protection
    };
    // SAFETY: changes only how mapped pages may be used. `PROT_*` are `VM_PROT_*`.
    let result = unsafe { mach_vm_protect(mach_task_self_, start as u64, length as u64, 0, to) };
    if result != 0 {
        return Err(format!("memory protection: Mach error {result}"));
    }
    Ok(())
}

/// How the page at `addr` may be used now.
pub(super) fn protection(addr: usize) -> Result<i32, String> {
    let (mut start, mut size) = (addr as u64, 0);
    let mut region = Region::default();
    let mut count = (size_of::<Region>() / size_of::<i32>()) as u32;
    let mut object = 0;
    // SAFETY: the region's record is of the size that `count` tells.
    let result = unsafe {
        mach_vm_region(
            mach_task_self_,
            &mut start,
            &mut size,
            BASIC_INFO,
            (&raw mut region).cast(),
            &mut count,
            &mut object,
        )
    };
    // It answers with the next region if none holds the address.
    if result != 0 || start > addr as u64 {
        return Err(format!("{addr:#x} is not mapped"));
    }
    Ok(region.protection)
}

/// Changes the byte at `at`, which is `from`, to `to`. Its page stays code
/// throughout, as what it may be used for only gains writing.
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
