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

/// Every standard name, by its number.
const STANDARD: [&str; 81] = [
    "accept",
    "accept-charset",
    "accept-encoding",
    "accept-language",
    "accept-ranges",
    "access-control-allow-credentials",
    "access-control-allow-headers",
    "access-control-allow-methods",
    "access-control-allow-origin",
    "access-control-expose-headers",
    "access-control-max-age",
    "access-control-request-headers",
    "access-control-request-method",
    "age",
    "allow",
    "alt-svc",
    "authorization",
    "cache-control",
    "cache-status",
    "cdn-cache-control",
    "connection",
    "content-disposition",
    "content-encoding",
    "content-language",
    "content-length",
    "content-location",
    "content-range",
    "content-security-policy",
    "content-security-policy-report-only",
    "content-type",
    "cookie",
    "dnt",
    "date",
    "etag",
    "expect",
    "expires",
    "forwarded",
    "from",
    "host",
    "if-match",
    "if-modified-since",
    "if-none-match",
    "if-range",
    "if-unmodified-since",
    "last-modified",
    "link",
    "location",
    "max-forwards",
    "origin",
    "pragma",
    "proxy-authenticate",
    "proxy-authorization",
    "public-key-pins",
    "public-key-pins-report-only",
    "range",
    "referer",
    "referrer-policy",
    "refresh",
    "retry-after",
    "sec-websocket-accept",
    "sec-websocket-extensions",
    "sec-websocket-key",
    "sec-websocket-protocol",
    "sec-websocket-version",
    "server",
    "set-cookie",
    "strict-transport-security",
    "te",
    "trailer",
    "transfer-encoding",
    "user-agent",
    "upgrade",
    "upgrade-insecure-requests",
    "vary",
    "via",
    "warning",
    "www-authenticate",
    "x-content-type-options",
    "x-dns-prefetch-control",
    "x-frame-options",
    "x-xss-protection",
];

impl Headers {
    pub(in crate::api::http) unsafe fn entries(&self) -> &[Header] {
        if self.length == 0 || self.length > MOST_HEADERS {
            return &[];
        }
        unsafe { std::slice::from_raw_parts(self.entries, self.length) }
    }

    /// All of them, also those that no plugin gets to see otherwise.
    pub(crate) unsafe fn list_all(&self) -> Vec<(String, String)> {
        let named = |header: &Header| {
            // SAFETY: a live one.
            let (name, value) = unsafe {
                let name = if header.name.methods.is_null() {
                    let number = header.name.start.addr() & 0xFF;
                    STANDARD
                        .get(number)
                        .map_or_else(|| format!("header {number}"), |&it| it.into())
                } else {
                    String::from_utf8_lossy(header.name.bytes()).into_owned()
                };
                (name, header.value.bytes())
            };
            (name, String::from_utf8_lossy(value).into_owned())
        };
        unsafe { self.entries() }.iter().map(named).collect()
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

#[cfg(test)]
mod tests {
    use super::{NAMES, STANDARD};

    #[test]
    fn both_lists_of_names_agree() {
        for (number, name) in NAMES {
            assert_eq!(STANDARD[number], name);
        }
    }
}
