//! Single platform and CPU-architecture capability boundary for the patching engine.
use super::Error;

/// Whether runtime binary indexing and inline hooking are implemented on this target.
pub const SUPPORTED: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));

/// Fails fast with [`Error::UnsupportedPlatform`] when running on a target without
/// an active engine backend.
#[inline]
pub fn require_supported() -> Result<(), Error> {
    if SUPPORTED {
        Ok(())
    } else {
        Err(Error::UnsupportedPlatform)
    }
}
