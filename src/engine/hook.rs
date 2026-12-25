//! Redirects functions, single calls and method tables.
//!
//! All of it happens before the program's threads start: nothing here stops
//! other threads from running what is being rewritten. Only [`byte`] may come later, on
//! the one thread that runs what it changes.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[path = "hook_linux.rs"]
mod platform;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub use platform::{byte, call, entry, words};

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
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

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
pub use unsupported::{byte, call, entry, words};
