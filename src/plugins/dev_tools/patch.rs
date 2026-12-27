//! Lets everyone use the developer tools, and record requests in them, while the plugin is
//! on.
use super::{
    find::{STEPS, find, page, recorder},
    settings::SETTINGS,
};
use crate::engine::patch::{Patch, call, function};
use std::{ffi::c_void, sync::OnceLock};

type AllowedFn = unsafe extern "C" fn(*const c_void, *mut c_void) -> bool;

static ALLOWED: OnceLock<AllowedFn> = OnceLock::new();

pub fn ready() -> bool {
    ALLOWED.get().is_some()
}

pub(crate) static PATCH: Patch<usize> = Patch {
    name: "Developer tools",
    find: |discord| find(discord.index),
    replacement: &[function(|&found| found, &ALLOWED, allowed_detour)],
    ..Patch::BASE
};

unsafe extern "C" fn allowed_detour(accounts: *const c_void, app: *mut c_void) -> bool {
    let allowed = unsafe { ALLOWED.wait()(accounts, app) };
    allowed || enabled()
}

pub fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}

type StaffFn = unsafe extern "C" fn(*const c_void) -> bool;

static STAFF: [OnceLock<StaffFn>; STEPS] = [const { OnceLock::new() }; STEPS];

pub(crate) static RECORDER: Patch<[usize; STEPS]> = Patch {
    name: "Recording requests",
    find: |discord| recorder(discord.index),
    replacement: &[
        call(|found| found[0], &STAFF[0], staff_detour::<0>),
        call(|found| found[1], &STAFF[1], staff_detour::<1>),
        call(|found| found[2], &STAFF[2], staff_detour::<2>),
        call(|found| found[3], &STAFF[3], staff_detour::<3>),
        call(|found| found[4], &STAFF[4], staff_detour::<4>),
        call(|found| found[5], &STAFF[5], staff_detour::<5>),
        call(|found| found[6], &STAFF[6], staff_detour::<6>),
    ],
    ..Patch::BASE
};

unsafe extern "C" fn staff_detour<const STEP: usize>(client: *const c_void) -> bool {
    let staff = unsafe { STAFF[STEP].wait()(client) };
    staff || enabled()
}

type BeginFn = unsafe extern "C" fn(*mut u8, *mut c_void) -> usize;

static BEGIN: OnceLock<BeginFn> = OnceLock::new();
static BODIES: OnceLock<usize> = OnceLock::new();

pub(crate) static PAGE: Patch<(usize, usize)> = Patch {
    name: "Recording bodies",
    find: |discord| page(discord.index),
    replacement: &[function(|&(begin, _)| begin, &BEGIN, begin_detour)],
    ready: |(_, bodies)| {
        let _ = BODIES.set(bodies);
        Ok(())
    },
    ..Patch::BASE
};

/// Runs once for each page, as it opens. The switch on it works as ever after.
unsafe extern "C" fn begin_detour(page: *mut u8, app: *mut c_void) -> usize {
    if let Some(&bodies) = BODIES.get()
        && enabled()
    {
        // SAFETY: a `bool` of the page, which is being made.
        unsafe { page.add(bodies).write(1) };
    }
    unsafe { BEGIN.wait()(page, app) }
}
