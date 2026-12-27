//! Redirects functions, single calls and method tables.
//!
//! All of it happens before the program's threads start: nothing here stops
//! other threads from running what is being rewritten. Only [`byte`] may come later, on
//! the one thread that runs what it changes.
#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
))]
#[cfg_attr(target_os = "linux", path = "linux.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
#[cfg_attr(target_os = "windows", path = "windows.rs")]
mod os;
#[cfg(all(
    test,
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
))]
mod tests;
#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
))]
mod x86;

#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
))]
pub use os::byte;
#[cfg(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
))]
pub use x86::{call, entry, words};

#[cfg(not(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
)))]
mod unsupported {
    /// # Safety
    /// Does nothing here.
    pub unsafe fn entry(_target: usize, _detour: usize) -> Result<usize, String> {
        Err(crate::engine::UNSUPPORTED.into())
    }

    /// # Safety
    /// Does nothing here.
    pub unsafe fn call(_site: usize, _detour: usize) -> Result<usize, String> {
        Err(crate::engine::UNSUPPORTED.into())
    }

    /// # Safety
    /// Does nothing here.
    pub unsafe fn words(_writes: &[(usize, usize)]) -> Result<(), String> {
        Err(crate::engine::UNSUPPORTED.into())
    }

    /// # Safety
    /// Does nothing here.
    pub unsafe fn byte(_at: usize, _from: u8, _to: u8) -> Result<(), String> {
        Err(crate::engine::UNSUPPORTED.into())
    }
}

#[cfg(not(all(
    any(target_os = "linux", target_os = "macos", target_os = "windows"),
    target_arch = "x86_64"
)))]
pub use unsupported::{byte, call, entry, words};
