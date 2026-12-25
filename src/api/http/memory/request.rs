//! A request as Discord has it.
use super::{heap::Buffer, shared::Shared};

/// An `http::HeaderMap`. Its slots find a header by hash; headers with more than
/// one value keep the others in `more`.
#[repr(C)]
pub struct Headers {
    pub(in crate::api::http) danger: [usize; 3],
    pub(in crate::api::http) capacity: usize,
    pub(in crate::api::http) entries: *mut Header,
    pub(in crate::api::http) length: usize,
    pub(in crate::api::http) more: [usize; 3],
    pub(in crate::api::http) slots: *mut u8,
    pub(in crate::api::http) slot_count: usize,
    pub(in crate::api::http) mask: usize,
}

#[repr(C)]
pub(in crate::api::http) struct Header {
    pub(in crate::api::http) links: [usize; 3],
    pub(in crate::api::http) value: Shared,
    pub(in crate::api::http) sensitive: usize,
    /// Without methods, `start` is the number of a standard name.
    pub(in crate::api::http) name: Shared,
    pub(in crate::api::http) hash: usize,
}

/// No request or response has near as many headers.
pub(super) const MOST_HEADERS: usize = 256;

/// The numbers of the standard names plugins may see. Those that carry
/// credentials are left out on purpose.
pub(super) const NAMES: [(usize, &str); 8] = [
    (0, "accept"),
    (3, "accept-language"),
    (29, "content-type"),
    (32, "date"),
    (48, "origin"),
    (55, "referer"),
    (58, "retry-after"),
    (70, "user-agent"),
];

impl Headers {
    pub(in crate::api::http) unsafe fn entries(&self) -> &[Header] {
        if self.length == 0 || self.length > MOST_HEADERS {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.entries, self.length) }
    }

    /// The headers that have a name plugins may see.
    pub unsafe fn list(&self) -> Vec<(String, String)> {
        unsafe { self.entries() }
            .iter()
            .filter_map(|header| {
                let name = if header.name.methods.is_null() {
                    let number = header.name.start.addr() & 0xFF;
                    let (_, name) = NAMES.iter().find(|(known, _)| *known == number)?;
                    (*name).to_owned()
                } else {
                    std::str::from_utf8(unsafe { header.name.bytes() })
                        .ok()?
                        .to_owned()
                };
                let value = std::str::from_utf8(unsafe { header.value.bytes() }).ok()?;
                Some((name, value.to_owned()))
            })
            .collect()
    }
}

/// A request, as Discord's API client hands it to its transport.
#[repr(C)]
pub struct Request {
    pub headers: Headers,
    /// Whether to follow redirects: a kind, and an `Arc` when it is shared.
    pub redirect: [usize; 3],
    pub body: Body,
    pub url: Buffer,
    pub(in crate::api::http) timeouts: [usize; 6],
    /// An `http::Method`, whose first byte is its number.
    pub method: [u8; 24],
    /// Numbers that tell requests apart, the second counting them.
    pub ids: [usize; 3],
    /// The name of its route, an `Arc<str>`.
    pub route: [usize; 2],
    pub label: [usize; 5],
    pub(in crate::api::http) flags: usize,
}

#[repr(C)]
pub struct Body {
    pub kind: usize,
    pub bytes: Shared,
    pub(in crate::api::http) rest: [usize; 2],
}

pub const NO_BODY: usize = 2;

pub const BYTES: usize = 3;
