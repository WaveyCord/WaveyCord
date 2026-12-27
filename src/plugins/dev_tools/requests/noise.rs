//! Leaves out of the list what Discord asks for all the time and nobody looks for.
use crate::{
    api::messages::{self, ViewId},
    engine::patch::{Patch, function, keep},
    plugins::dev_tools::{
        find::{Matches, matches},
        patch::enabled,
        settings::SETTINGS,
    },
    ui::{
        Div,
        kit::{self, Choice},
    },
};
use std::{cell::Cell, ffi::c_void, sync::OnceLock};

/// How the paths of what is noise end.
const NOISE: [&str; 5] = [
    "/science",
    "/metrics",
    "/metrics/v2",
    "/track",
    "/current_revision.txt",
];

type MatchesFn = unsafe extern "C" fn(*const c_void, *const u8) -> bool;
type RefilterFn = unsafe extern "C" fn(*mut c_void, *mut c_void);

static MATCHES: OnceLock<MatchesFn> = OnceLock::new();
static REFILTER: OnceLock<RefilterFn> = OnceLock::new();
static ADDRESS: OnceLock<usize> = OnceLock::new();

thread_local! {
    /// Whether what is listed was chosen by another setting.
    static CHANGED: Cell<bool> = const { Cell::new(false) };
    /// The view that the page is in.
    static VIEW: Cell<Option<ViewId>> = const { Cell::new(None) };
}

pub(crate) static PATCH: Patch<Matches> = Patch {
    name: "Requests that are noise",
    find: |discord| matches(discord.index),
    replacement: &[
        function(|found| found.matches, &MATCHES, matches_detour),
        keep(|found| found.refilter, &REFILTER),
    ],
    ready: |found| {
        let _ = ADDRESS.set(found.address);
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn matches_detour(filter: *const c_void, request: *const u8) -> bool {
    let matches = unsafe { MATCHES.wait()(filter, request) };
    if !matches || !enabled() || !hidden() {
        return matches;
    }
    let Some(&at) = ADDRESS.get() else {
        return matches;
    };
    // SAFETY: a live request, which has the start and the length of its address there.
    let address = unsafe {
        let [start, length] = request.add(at).cast::<[usize; 2]>().read();
        std::slice::from_raw_parts(start as *const u8, length)
    };
    !noise(&String::from_utf8_lossy(address))
}

fn hidden() -> bool {
    !SETTINGS.get().noise
}

fn noise(address: &str) -> bool {
    let end = address.find(['?', '#', ' ']).unwrap_or(address.len());
    let path = address[..end].trim_end_matches('/');
    NOISE.iter().any(|noise| path.ends_with(noise))
}

/// Has `page` list what the setting is for, if that changed. This is before it is drawn.
///
/// # Safety
/// The page is live and about to be drawn, with this context.
pub(super) unsafe fn prepare(page: *mut c_void, context: *mut c_void) {
    if CHANGED.take()
        && let Some(refilter) = REFILTER.get()
    {
        unsafe { refilter(page, context) };
    }
}

/// What shows and hides the noise, filled while it is hidden.
///
/// # Safety
/// `window` and `context` are those that the page is drawn with.
pub(super) unsafe fn button(window: *mut c_void, context: *mut c_void) -> Option<Div> {
    REFILTER.get()?;
    // SAFETY: a context starts with the app.
    let app = unsafe {
        VIEW.set(messages::current_view(window.cast()));
        context.cast::<*mut c_void>().read()
    };
    let draw = |page: &mut kit::Page| {
        let choice = Choice::new("noise", "Hide noise", hidden(), |app| {
            SETTINGS.change(|settings| settings.noise = !settings.noise);
            CHANGED.set(true);
            if let Some(view) = VIEW.get() {
                app.redraw_view(view);
            }
        });
        if let Some(button) = page.small(choice) {
            page.whole(button);
        }
    };
    unsafe { kit::page("requests", window, app, &draw) }
}

#[cfg(test)]
mod tests {
    use super::noise;

    #[test]
    fn only_what_ends_like_noise_is() {
        assert!(noise("discord.com/api/v9/science"));
        assert!(noise("discord.com/api/v9/metrics/v2?a=b"));
        assert!(!noise("discord.com/api/v9/channels/1/messages?q=/science"));
        assert!(!noise("discord.com/api/v9/conscience"));
    }
}
