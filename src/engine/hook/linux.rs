//! How Linux maps and protects memory.
use super::x86::{PAGE, REACH, STEP};
use std::ffi::c_void;

/// What memory may be used for.
pub(super) const READ: i32 = libc::PROT_READ;
pub(super) const WRITE: i32 = libc::PROT_WRITE;
pub(super) const EXECUTE: i32 = libc::PROT_EXEC;

/// A writable page near `target`, to be sealed with [`seal`].
pub(super) fn page_near(target: usize) -> Result<usize, String> {
    let page = target & !(PAGE - 1);
    for step in (STEP..REACH).step_by(STEP) {
        for hint in [page.checked_sub(step), page.checked_add(step)] {
            let Some(hint) = hint else { continue };
            // SAFETY: asks for an unused page, and replaces no mapping.
            let got = unsafe {
                libc::mmap(
                    hint as *mut c_void,
                    PAGE,
                    libc::PROT_READ | libc::PROT_WRITE,
                    libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_FIXED_NOREPLACE,
                    -1,
                    0,
                )
            };
            if got != libc::MAP_FAILED {
                return Ok(got.expose_provenance());
            }
        }
    }
    Err("no free memory near the target".into())
}

pub(super) fn protect(start: usize, length: usize, protection: i32) -> Result<(), String> {
    // SAFETY: changes only how mapped pages may be used.
    let failed = unsafe { libc::mprotect(start as *mut c_void, length, protection) } != 0;
    if failed {
        return Err(format!(
            "memory protection: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

/// How the page at `addr` may be used now.
pub(super) fn protection(addr: usize) -> Result<i32, String> {
    let maps = std::fs::read_to_string("/proc/self/maps").map_err(|error| error.to_string())?;
    maps.lines()
        .find_map(|line| {
            let mut fields = line.split_ascii_whitespace();
            let (start, end) = fields.next()?.split_once('-')?;
            let start = usize::from_str_radix(start, 16).ok()?;
            let end = usize::from_str_radix(end, 16).ok()?;
            let flags = fields.next()?.as_bytes();
            (start..end).contains(&addr).then(|| {
                [libc::PROT_READ, libc::PROT_WRITE, libc::PROT_EXEC]
                    .into_iter()
                    .zip(flags)
                    .filter(|&(_, &flag)| flag != b'-')
                    .fold(0, |all, (bit, _)| all | bit)
            })
        })
        .ok_or_else(|| format!("{addr:#x} is not mapped"))
}

/// Changes the byte at `at`, which is `from`, to `to`.
///
/// # Safety
/// The program runs well with either, and no other thread is running it.
pub unsafe fn byte(at: usize, from: u8, to: u8) -> Result<(), String> {
    use std::os::unix::fs::FileExt;
    // SAFETY: the caller's word that this is mapped code.
    if unsafe { (at as *const u8).read_volatile() } != from {
        return Err(format!("the byte at {at:#x} is another one"));
    }
    // Written through the kernel, the page never has to stop being code.
    let memory = std::fs::File::options().write(true).open("/proc/self/mem");
    let written = memory.and_then(|memory| memory.write_all_at(&[to], at as u64));
    written.map_err(|error| format!("{at:#x} cannot be written: {error}"))
}
