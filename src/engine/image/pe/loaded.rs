//! The running program, as the loader mapped it.
use super::{Layout, invalid};
use crate::engine::image::Image;
use std::ffi::c_void;

/// What the loader maps of the headers at least.
const PAGE: usize = 0x1000;

unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
}

impl Image {
    /// The running executable.
    pub fn loaded() -> Result<Self, String> {
        // SAFETY: no name asks for the executable itself, which stays loaded.
        let base = unsafe { GetModuleHandleW(std::ptr::null()) }.addr();
        if base == 0 {
            return Err("the executable was not found".into());
        }
        // SAFETY: the loader maps the headers at the base, for good.
        let memory =
            |length: usize| unsafe { std::slice::from_raw_parts(base as *const u8, length) };
        let read = |length: usize| Layout::read(memory(length)).map_err(|error| error.to_string());
        // The first page tells how long they are.
        let length = read(PAGE).map_or(PAGE, |layout| layout.headers.max(PAGE));
        let layout = read(length)?;
        let image = layout.image(base, |section| {
            let addr = base.checked_add(section.addr).ok_or_else(invalid)?;
            // SAFETY: a readable section that the loader mapped for good.
            Ok(unsafe { std::slice::from_raw_parts(addr as *const u8, section.size) })
        });
        let image = image.map_err(|error| error.to_string())?;
        if image.segments.is_empty() {
            return Err("the executable's sections were not found".into());
        }
        Ok(image)
    }
}
