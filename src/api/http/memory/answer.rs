//! What comes back.
use super::{
    heap::{Buffer, HEAP},
    json::Json,
    request::Headers,
    shared::Shared,
};
use std::{ffi::c_void, mem::ManuallyDrop};

/// A `Box<dyn _>`, or a pointer to what one holds.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Object {
    pub data: *mut c_void,
    pub methods: *const usize,
}

/// A boxed future of Discord's, freed with it.
pub struct Future(pub Object);

impl Drop for Future {
    fn drop(&mut self) {
        let Object { data, methods } = self.0;
        // SAFETY: a live box from Discord's allocator, let go of once.
        unsafe {
            let [drop, size, align] = methods.cast::<[usize; 3]>().read();
            if drop != 0 {
                crate::engine::patch::fn_at::<unsafe extern "C" fn(*mut c_void)>(drop)(data);
            }
            if size != 0 {
                (HEAP.wait().free)(data.cast(), size, align);
            }
        }
    }
}

/// A response of the API, whole.
#[repr(C)]
pub struct Answer {
    pub headers: Headers,
    pub status: u16,
    pub body: Shared,
}

/// Why a request came to nothing: what the API said, or else what went wrong.
#[repr(C)]
pub struct Failure {
    /// Whether the API gave a code, or beyond that another kind of failure.
    pub(in crate::api::http) kind: usize,
    pub(in crate::api::http) code: usize,
    pub message: Buffer,
    pub body: Json,
    pub status: u16,
}

/// What polling a request gives.
#[repr(C)]
pub union Polled {
    pub state: usize,
    pub answer: ManuallyDrop<Answer>,
    pub failed: ManuallyDrop<Failed>,
}

#[repr(C)]
pub struct Failed {
    pub(in crate::api::http) state: usize,
    pub failure: Failure,
}

pub const WAITING: usize = usize::MAX - 1;

pub const FAILED: usize = usize::MAX;

impl Failure {
    /// Whether this is what the API answered, with a status and a body.
    pub fn answered(&self) -> bool {
        self.kind < 2
    }
}
