//! Has Discord explain an error.
use super::{answer::Failure, json::text};
use std::ffi::c_void;

/// `fmt(&value, &mut Formatter) -> bool`, true if it fails.
pub type ShowFn = unsafe extern "C" fn(*const Failure, *mut Formatter) -> bool;

/// A `core::fmt::Formatter` that asks for nothing special.
#[repr(C)]
pub struct Formatter {
    pub(in crate::api::http) out: *mut String,
    pub(in crate::api::http) methods: &'static WriteMethods,
    pub(in crate::api::http) options: usize,
}

/// The method table of a `dyn fmt::Write`.
#[repr(C)]
pub(in crate::api::http) struct WriteMethods {
    pub(in crate::api::http) drop: usize,
    pub(in crate::api::http) size: usize,
    pub(in crate::api::http) align: usize,
    pub(in crate::api::http) text: unsafe extern "C" fn(*mut String, *const u8, usize) -> bool,
    pub(in crate::api::http) letter: unsafe extern "C" fn(*mut String, u32) -> bool,
    pub(in crate::api::http) formatted:
        unsafe extern "C" fn(*mut String, *const c_void, *const c_void) -> bool,
}

pub(super) static TO_STRING: WriteMethods = WriteMethods {
    drop: 0,
    size: size_of::<String>(),
    align: align_of::<String>(),
    text: write_text,
    letter: write_letter,
    formatted: write_formatted,
};

pub(super) unsafe extern "C" fn write_text(
    out: *mut String,
    start: *const u8,
    length: usize,
) -> bool {
    // SAFETY: a `str` to add to the string being written.
    unsafe { (*out).push_str(&text(start.expose_provenance(), length)) };
    false
}

pub(super) unsafe extern "C" fn write_letter(out: *mut String, letter: u32) -> bool {
    unsafe { (*out).extend(char::from_u32(letter)) };
    false
}

/// Never needed: what formats goes by the two above.
pub(super) unsafe extern "C" fn write_formatted(
    _: *mut String,
    _: *const c_void,
    _: *const c_void,
) -> bool {
    true
}

/// What `failure` says of itself, as Discord puts it.
///
/// # Safety
/// `show` is Discord's own function for it.
pub unsafe fn explain(show: ShowFn, failure: &Failure) -> String {
    /// Filled with spaces, of no set width, and not aligned.
    const PLAIN: usize = 0xE000_0020;
    let mut out = String::new();
    let mut formatter = Formatter {
        out: &raw mut out,
        methods: &TO_STRING,
        options: PLAIN,
    };
    let failed = unsafe { show(failure, &raw mut formatter) };
    if failed || out.is_empty() {
        return "the request failed".into();
    }
    out
}
