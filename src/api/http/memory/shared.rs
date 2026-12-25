//! Bytes that are shared.
use super::heap::{Buffer, HEAP};
use std::{
    ffi::c_void,
    sync::{
        Arc,
        atomic::{AtomicPtr, Ordering},
    },
};

/// A `bytes::Bytes`: a slice, and how to share and free what it is part of.
#[repr(C)]
pub struct Shared {
    pub(in crate::api::http) methods: *const Methods,
    pub(in crate::api::http) start: *const u8,
    pub(in crate::api::http) length: usize,
    pub(in crate::api::http) owner: AtomicPtr<c_void>,
}

#[repr(C)]
pub(in crate::api::http) struct Methods {
    pub(in crate::api::http) clone:
        unsafe extern "C" fn(&AtomicPtr<c_void>, *const u8, usize) -> Shared,
    pub(in crate::api::http) into_vec:
        unsafe extern "C" fn(*mut c_void, *const u8, usize) -> Buffer,
    pub(in crate::api::http) into_mut:
        unsafe extern "C" fn(*mut c_void, *const u8, usize) -> Growing,
    pub(in crate::api::http) unique: unsafe extern "C" fn(&AtomicPtr<c_void>) -> bool,
    pub(in crate::api::http) drop: unsafe extern "C" fn(*mut c_void, *const u8, usize),
}

/// A `bytes::BytesMut`.
#[repr(C)]
pub(in crate::api::http) struct Growing {
    pub(in crate::api::http) start: *mut u8,
    pub(in crate::api::http) length: usize,
    pub(in crate::api::http) capacity: usize,
    /// 1 for a buffer of its own.
    pub(in crate::api::http) kind: usize,
}

/// For bytes that belong to an `Arc<Vec<u8>>` of ours.
pub(super) static OURS: Methods = Methods {
    clone: ours_clone,
    into_vec: ours_into_vec,
    into_mut: ours_into_mut,
    unique: ours_unique,
    drop: ours_drop,
};

impl Shared {
    pub fn new(bytes: Vec<u8>) -> Self {
        let bytes = Arc::new(bytes);
        Self {
            methods: &OURS,
            start: bytes.as_ptr(),
            length: bytes.len(),
            owner: AtomicPtr::new(Arc::into_raw(bytes).cast_mut().cast()),
        }
    }

    pub unsafe fn bytes(&self) -> &[u8] {
        if self.length == 0 {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.start, self.length) }
    }

    /// Lets go of these bytes, which must not be used again.
    pub unsafe fn release(&self) {
        let owner = self.owner.load(Ordering::Acquire);
        unsafe { ((*self.methods).drop)(owner, self.start, self.length) };
    }
}

pub(super) unsafe extern "C" fn ours_clone(
    owner: &AtomicPtr<c_void>,
    start: *const u8,
    length: usize,
) -> Shared {
    let owner = owner.load(Ordering::Acquire);
    unsafe { Arc::increment_strong_count(owner.cast::<Vec<u8>>()) };
    Shared {
        methods: &OURS,
        start,
        length,
        owner: AtomicPtr::new(owner),
    }
}

pub(super) unsafe extern "C" fn ours_into_vec(
    owner: *mut c_void,
    start: *const u8,
    length: usize,
) -> Buffer {
    unsafe {
        let copy = HEAP.wait().text(std::slice::from_raw_parts(start, length));
        ours_drop(owner, start, length);
        copy
    }
}

pub(super) unsafe extern "C" fn ours_into_mut(
    owner: *mut c_void,
    start: *const u8,
    length: usize,
) -> Growing {
    let copy = unsafe { ours_into_vec(owner, start, length) };
    Growing {
        start: copy.start,
        length: copy.length,
        capacity: copy.capacity,
        kind: 1,
    }
}

/// Never, so that Discord copies the bytes rather than taking our buffer over.
pub(super) unsafe extern "C" fn ours_unique(_: &AtomicPtr<c_void>) -> bool {
    false
}

pub(super) unsafe extern "C" fn ours_drop(owner: *mut c_void, _: *const u8, _: usize) {
    drop(unsafe { Arc::from_raw(owner.cast::<Vec<u8>>()) });
}
