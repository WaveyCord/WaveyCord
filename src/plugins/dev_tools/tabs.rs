//! Puts the page of requests first, and has the tools open on it.
use super::{
    find::{Tabs, tabs},
    patch::enabled,
};
use crate::{
    api::http::memory::{Buffer, HEAP},
    engine::patch::{Patch, call, function},
};
use std::{ffi::c_void, sync::OnceLock};

type StripFn = unsafe extern "C" fn(*mut Buffer, *mut c_void) -> *mut Buffer;
type LeftFn = unsafe extern "C" fn(*mut c_void, u64);

static STRIP: OnceLock<StripFn> = OnceLock::new();
static LEFT: OnceLock<LeftFn> = OnceLock::new();
static REQUESTS: OnceLock<u8> = OnceLock::new();

pub(crate) static PATCH: Patch<Tabs> = Patch {
    name: "The page of requests first",
    find: |discord| tabs(discord.index),
    replacement: &[
        function(|found| found.strip, &STRIP, strip_detour),
        call(|found| found.left, &LEFT, left_detour),
    ],
    ready: |found| {
        let _ = REQUESTS.set(found.requests);
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn strip_detour(out: *mut Buffer, all: *mut c_void) -> *mut Buffer {
    unsafe {
        let out = STRIP.wait()(out, all);
        if let (Some(&requests), Some(heap)) = (REQUESTS.get(), HEAP.get())
            && enabled()
        {
            // SAFETY: the `Vec<u8>` that was just made, which is laid out as a `String`.
            let shown = &mut *out;
            let tabs = if shown.length > 0 {
                std::slice::from_raw_parts(shown.start, shown.length)
            } else {
                &[]
            };
            let tabs = first(requests, tabs);
            shown.replace(heap, &tabs);
        }
        out
    }
}

fn first(tab: u8, tabs: &[u8]) -> Vec<u8> {
    let rest = tabs.iter().copied().filter(|other| *other != tab);
    std::iter::once(tab).chain(rest).collect()
}

/// Above the width, which is an `f32`.
const TAB: u32 = 32;

/// Runs once, as the tools are first drawn. The overview is what they are left on by
/// those who never chose a tab.
unsafe extern "C" fn left_detour(app: *mut c_void, left: u64) {
    const OVERVIEW: u8 = 0;
    let left = match REQUESTS.get() {
        Some(&requests) if (left >> TAB) as u8 == OVERVIEW && enabled() => {
            left | u64::from(requests) << TAB
        }
        _ => left,
    };
    unsafe { LEFT.wait()(app, left) }
}

#[cfg(test)]
mod tests {
    use super::first;

    #[test]
    fn a_tab_goes_first_and_shows_once() {
        assert_eq!(first(82, &[1, 2, 0]), [82, 1, 2, 0]);
        assert_eq!(first(82, &[1, 82]), [82, 1]);
        assert_eq!(first(82, &[]), [82]);
    }
}
