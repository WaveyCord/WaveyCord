//! Evidence-based inventory and native export lookup; not a replacement Cargo registry.
use std::{
    collections::BTreeMap,
    ffi::{CStr, c_void},
    ptr::NonNull,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Library<'a> {
    pub name: &'a str,
    /// Missing when the binary embeds a source path but no package version.
    pub version: Option<&'a str>,
    /// Byte offset of the embedded source-path evidence, not a callable address.
    pub evidence_offset: usize,
}

/// Finds retained Rust source-path evidence in ELF or Mach-O bytes.
///
/// This is necessarily incomplete: stripped paths, dead code and private git
/// dependencies may leave no package/version information in a release binary.
pub fn libraries(bytes: &[u8]) -> Vec<Library<'_>> {
    let mut found = BTreeMap::new();
    for (at, _) in bytes
        .windows(5)
        .enumerate()
        .filter(|(_, word)| *word == b"/src/")
    {
        let before = &bytes[at.saturating_sub(512)..at];
        let directory = before
            .rsplit(|byte| matches!(byte, b'/' | b'\\'))
            .next()
            .unwrap_or_default();
        let Ok(directory) = std::str::from_utf8(directory) else {
            continue;
        };
        let token = directory
            .rsplit_once("__")
            .map_or(directory, |(_, package)| package);
        let parsed = token.match_indices('-').rev().find_map(|(split, _)| {
            let name = &token[..split];
            let version = &token[split + 1..];
            let core = version.split(['-', '+']).next()?;
            let parts = core.split('.').collect::<Vec<_>>();
            (parts.len() == 3
                && parts
                    .iter()
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
                && version
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+'))
                && !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')))
            .then_some((name, Some(version)))
        });
        let vendored = before.windows(8).any(|part| part == b"/vendor/");
        let Some((name, version)) = parsed.or_else(|| {
            (vendored
                && !token.is_empty()
                && token
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')))
            .then_some((token, None))
        }) else {
            continue;
        };
        found.entry((name, version)).or_insert(Library {
            name,
            version,
            evidence_offset: at - token.len(),
        });
    }
    found.into_values().collect()
}

/// Looks up a dynamic export owned by the running executable, not a dependency.
///
/// Does not call the address or assume a Rust ABI. A caller must independently
/// validate the exact function signature, build, thread and object lifetimes.
/// Hidden/statically linked Rust functions are not exported by this mechanism.
#[cfg(target_os = "windows")]
pub fn symbol(name: &CStr) -> Option<NonNull<c_void>> {
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const std::ffi::c_char) -> *mut c_void;
    }
    // Reads the executable's own table of exports, without calling the symbol. No name
    // asks for the executable itself, so a dependency's export is not found.
    NonNull::new(unsafe { GetProcAddress(GetModuleHandleW(std::ptr::null()), name.as_ptr()) })
}

/// Looks up a dynamic export owned by the running executable, not a dependency.
///
/// Does not call the address or assume a Rust ABI. A caller must independently
/// validate the exact function signature, build, thread and object lifetimes.
/// Hidden/statically linked Rust functions are not exported by this mechanism.
#[cfg(not(target_os = "windows"))]
pub fn symbol(name: &CStr) -> Option<NonNull<c_void>> {
    use std::{os::unix::ffi::OsStrExt, path::Path};
    // dlsym/dladdr inspect loader-owned tables without calling the symbol.
    let address = NonNull::new(unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) })?;
    let mut information = std::mem::MaybeUninit::<libc::Dl_info>::zeroed();
    if unsafe { libc::dladdr(address.as_ptr(), information.as_mut_ptr()) } == 0 {
        return None;
    }
    let information = unsafe { information.assume_init() };
    if information.dli_fname.is_null() {
        return None;
    }
    let owner = unsafe { CStr::from_ptr(information.dli_fname) };
    let owner = Path::new(std::ffi::OsStr::from_bytes(owner.to_bytes()))
        .canonicalize()
        .ok()?;
    (owner == std::env::current_exe().ok()?.canonicalize().ok()?).then_some(address)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_bazel_registry_and_vendored_paths_without_inventing_versions() {
        let bytes = b"\0external/+desktop_crates+ld_desktop_crates__tokio-1.54.1/src/sync.rs\0/home/build/.cargo/registry/src/index/async-compression-0.4.52/src/lib.rs\0/desktop/vendor/gpui/src/lib.rs\0/vendor/test-1.2.3-beta.1+local/src/lib.rs\0/other/not-a-crate-1.x.0/src/foo.rs";
        let libraries = libraries(bytes);
        assert_eq!(
            libraries
                .iter()
                .map(|library| (library.name, library.version))
                .collect::<Vec<_>>(),
            [
                ("async-compression", Some("0.4.52")),
                ("gpui", None),
                ("test", Some("1.2.3-beta.1+local")),
                ("tokio", Some("1.54.1")),
            ]
        );
        for library in libraries {
            assert!(bytes[library.evidence_offset..].starts_with(library.name.as_bytes()));
        }
    }
    #[test]
    fn keeps_multiple_versions_and_deduplicates_repeated_evidence() {
        let bytes = b"/registry/hashbrown-0.16.0/src/lib.rs\0/registry/hashbrown-0.17.1/src/lib.rs\0/registry/hashbrown-0.17.1/src/map.rs";
        assert_eq!(libraries(bytes).len(), 2);
        assert!(libraries(&[0xff; 100]).is_empty());
    }
    #[test]
    fn missing_or_dependency_owned_exports_are_not_host_symbols() {
        assert!(symbol(c"waveycord_nonexistent_export").is_none());
        assert!(symbol(c"malloc").is_none());
    }
}
