//! Keeps the whole address of each request that is recorded, of which Discord leaves out what
//! may be private: codes, tokens and the names of files.
use super::{find::address, patch::enabled};
use crate::{
    api::http::{
        self,
        memory::{Buffer, HEAP},
    },
    engine::patch::{Patch, call},
};
use std::sync::OnceLock;

type ShortenFn = unsafe extern "C" fn(*mut Buffer, *const u8, usize) -> *mut Buffer;

/// Goes after the address of one that got an answer of the user's.
const OVERRIDDEN: &str = " (overridden)";

static SHORTEN: OnceLock<ShortenFn> = OnceLock::new();

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Whole addresses of requests",
    find: |discord| address(discord.index),
    replacement: &[call(|&found| found, &SHORTEN, shorten_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn shorten_detour(
    out: *mut Buffer,
    url: *const u8,
    length: usize,
) -> *mut Buffer {
    unsafe {
        let out = SHORTEN.wait()(out, url, length);
        if let Some(heap) = HEAP.get()
            && enabled()
        {
            // SAFETY: Discord's own `&str`, and the `String` it just made of it.
            let url = std::slice::from_raw_parts(url, length);
            // An overridden one is made to us instead.
            let asked = std::str::from_utf8(url).ok().and_then(http::asked);
            let asked = asked.map(|asked| asked + OVERRIDDEN);
            let url = asked.as_ref().map_or(url, |asked| asked.as_bytes());
            (*out).replace(heap, without_scheme(url));
        }
        out
    }
}

/// As the shortened ones show too.
fn without_scheme(url: &[u8]) -> &[u8] {
    const AFTER: &[u8] = b"://";
    let at = url.windows(AFTER.len()).position(|part| part == AFTER);
    at.map_or(url, |at| &url[at + AFTER.len()..])
}

#[cfg(test)]
mod tests {
    use super::without_scheme;

    #[test]
    fn addresses_lose_only_their_scheme() {
        assert_eq!(without_scheme(b"https://a.b/c?d=e"), b"a.b/c?d=e");
        assert_eq!(without_scheme(b"a.b/c"), b"a.b/c");
    }
}
