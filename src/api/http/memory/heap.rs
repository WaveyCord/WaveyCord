//! Discord's allocator, and memory from it.
use std::{ffi::c_void, sync::OnceLock};

/// Discord's allocator. What it is given to free must come from it.
#[derive(Clone, Copy)]
pub struct Heap {
    pub alloc: unsafe extern "C" fn(usize, usize) -> *mut u8,
    pub free: unsafe extern "C" fn(*mut u8, usize, usize),
}

pub static HEAP: OnceLock<Heap> = OnceLock::new();

impl Heap {
    /// A copy of `bytes`, aligned to `align`. Running out of memory is fatal
    /// here, as it is in the rest of Discord.
    pub fn copy(&self, bytes: &[u8], align: usize) -> *mut u8 {
        if bytes.is_empty() {
            return std::ptr::without_provenance_mut(align);
        }
        // SAFETY: a fresh buffer of that size.
        unsafe {
            let buffer = (self.alloc)(bytes.len(), align);
            if buffer.is_null() {
                std::process::abort();
            }
            buffer.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
            buffer
        }
    }

    /// Memory for `count` of `T`.
    pub fn room<T>(&self, count: usize) -> *mut T {
        if count == 0 {
            return std::ptr::without_provenance_mut(align_of::<T>());
        }
        // SAFETY: a fresh buffer of that size.
        let buffer = unsafe { (self.alloc)(count * size_of::<T>(), align_of::<T>()) };
        if buffer.is_null() {
            std::process::abort();
        }
        buffer.cast::<c_void>().cast()
    }

    pub fn text(&self, bytes: &[u8]) -> Buffer {
        Buffer {
            capacity: bytes.len(),
            start: self.copy(bytes, 1),
            length: bytes.len(),
        }
    }
}

/// A `Vec<u8>` or `String`.
#[repr(C)]
pub struct Buffer {
    pub capacity: usize,
    pub start: *mut u8,
    pub length: usize,
}

impl Buffer {
    pub unsafe fn bytes(&self) -> &[u8] {
        if self.length == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.start, self.length) }
    }

    /// Puts `bytes` in place of what it holds.
    pub unsafe fn replace(&mut self, heap: &Heap, bytes: &[u8]) {
        let old = std::mem::replace(self, heap.text(bytes));
        unsafe { old.release(heap) };
    }

    /// Frees it, after which it must not be used again.
    pub unsafe fn release(&self, heap: &Heap) {
        if self.capacity > 0 {
            unsafe { (heap.free)(self.start, self.capacity, 1) };
        }
    }
}
