//! How this build of Discord keeps requests, responses and JSON in memory.
mod answer;
mod format;
mod heap;
mod json;
mod request;
mod shared;
#[cfg(test)]
mod tests;

pub use answer::{FAILED, Failed, Failure, Future, Object, Polled, WAITING};
pub use format::{ShowFn, explain};
pub use heap::{Buffer, HEAP, Heap};
use json::Entry;
pub use json::{Json, Objects};
use request::Header;
pub use request::{BYTES, Headers, NO_BODY, Request};
pub use shared::Shared;

const _: () = assert!(size_of::<Headers>() == 96);

const _: () = assert!(size_of::<Header>() == 104);

const _: () = assert!(size_of::<Shared>() == 32);

const _: () = assert!(size_of::<Buffer>() == 24);

const _: () = {
    use crate::engine::find::http;
    assert!(size_of::<Request>() == 0x168);
    assert!(std::mem::offset_of!(Request, body) as u64 == http::BODY);
    assert!(std::mem::offset_of!(Request, timeouts) as u64 == http::TIMEOUTS);
};

const _: () = assert!(size_of::<Polled>() == 0x88);

const _: () = assert!(std::mem::offset_of!(Failed, failure) == 8);

const _: () = assert!(std::mem::offset_of!(Failure, status) == 0x70);

const _: () = assert!(size_of::<Entry>() == 0x68);
