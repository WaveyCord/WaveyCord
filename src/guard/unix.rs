//! Memory that outlives the process, and where this library is, on Linux and macOS.
use std::{ffi::c_void, fs, io, os::fd::AsRawFd, path::PathBuf};

/// `length` bytes of `file` as memory that is the file's own.
///
/// # Safety
/// `file` is that long at least, and stays so.
pub(super) unsafe fn shared(file: &fs::File, length: usize) -> io::Result<*mut c_void> {
    // SAFETY: a new mapping, which replaces none.
    let mapped = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            length,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            file.as_raw_fd(),
            0,
        )
    };
    if mapped == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(mapped)
}

/// The file this library was loaded from, which only Linux tells here.
pub(super) fn library() -> Option<PathBuf> {
    let maps = fs::read_to_string("/proc/self/maps").ok()?;
    let line = maps.lines().find(|line| line.contains("waveycord_mod"))?;
    Some(PathBuf::from(&line[line.find('/')?..]))
}
