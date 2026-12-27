//! Memory that outlives the process, and where this library is, on Windows.
use std::{
    ffi::{OsString, c_void},
    fs, io,
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    path::PathBuf,
};

/// `PAGE_READWRITE`, and `FILE_MAP_READ | FILE_MAP_WRITE`.
const READ_WRITE: u32 = 0x04;
const MAP_READ_WRITE: u32 = 0x06;
/// `GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT`.
const FROM_ADDRESS: u32 = 0x04 | 0x02;
/// The longest path that Windows has.
const LONGEST: usize = 0x8000;

unsafe extern "system" {
    fn CreateFileMappingW(
        file: *mut c_void,
        security: *const c_void,
        protection: u32,
        size_high: u32,
        size_low: u32,
        name: *const u16,
    ) -> *mut c_void;
    fn MapViewOfFile(
        mapping: *mut c_void,
        access: u32,
        offset_high: u32,
        offset_low: u32,
        length: usize,
    ) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    fn GetModuleFileNameW(module: *mut c_void, name: *mut u16, length: u32) -> u32;
}

/// `length` bytes of `file` as memory that is the file's own.
///
/// # Safety
/// `file` is that long at least, and stays so.
pub(super) unsafe fn shared(file: &fs::File, length: usize) -> io::Result<*mut c_void> {
    // SAFETY: the file is open for reading and writing, and the mapping has no name.
    let mapping = unsafe {
        CreateFileMappingW(
            file.as_raw_handle(),
            std::ptr::null(),
            READ_WRITE,
            0,
            length as u32,
            std::ptr::null(),
        )
    };
    if mapping.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the mapping just made. The view keeps it alive once its handle is closed.
    let mapped = unsafe {
        let mapped = MapViewOfFile(mapping, MAP_READ_WRITE, 0, 0, length);
        let failed = io::Error::last_os_error();
        CloseHandle(mapping);
        if mapped.is_null() {
            return Err(failed);
        }
        mapped
    };
    Ok(mapped)
}

/// The file this library was loaded from.
pub(super) fn library() -> Option<PathBuf> {
    let mut module = std::ptr::null_mut();
    let here = library as *const c_void;
    // SAFETY: asks which module holds this very function, without keeping it loaded.
    if unsafe { GetModuleHandleExW(FROM_ADDRESS, here, &mut module) } == 0 {
        return None;
    }
    let mut name = vec![0; LONGEST];
    // SAFETY: the buffer is as long as is told.
    let length = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) };
    (length != 0 && (length as usize) < name.len())
        .then(|| PathBuf::from(OsString::from_wide(&name[..length as usize])))
}
