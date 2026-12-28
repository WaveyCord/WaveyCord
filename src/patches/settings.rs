//! Opens the staff-only settings pages locally, and draws ours in the place of
//! one of them.
use crate::{
    engine::{
        self,
        find::{
            settings::{self, Settings},
            ui::Ui,
        },
        patch::{AnyPatch, Patch, function},
    },
    guard, ui,
};
use std::{
    ffi::c_void,
    sync::{
        OnceLock,
        atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering},
    },
};

type NameFn = unsafe extern "C" fn(*mut ui::SharedString, u8) -> *mut ui::SharedString;
/// Either `draw(out, span, &[state, data, methods, window, context])` (packed) or
/// `draw(out, state, data, methods, window, context)` directly.
type DrawFn = unsafe extern "C" fn(
    *mut c_void,
    usize,
    usize,
    usize,
    *mut c_void,
    *const *mut c_void,
) -> *mut c_void;
type VisibilityFn = unsafe extern "C" fn(u8, u64) -> bool;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static PACKED: AtomicBool = AtomicBool::new(true);
static PAGE: AtomicU8 = AtomicU8::new(0);
/// Where the settings keep the number of the open page.
static OPEN: AtomicUsize = AtomicUsize::new(0);
static NAME: OnceLock<NameFn> = OnceLock::new();
static DRAW: OnceLock<DrawFn> = OnceLock::new();
static VISIBLE: OnceLock<VisibilityFn> = OnceLock::new();

/// Discord's elements, which our page and all of the plugins are drawn with.
static ELEMENTS: Patch<Ui> = Patch {
    name: "Discord's elements",
    shared: true,
    required: true,
    find: |discord| {
        let ui = discord.ui()?;
        ui.style.as_ref().ok_or("text cannot be styled")?;
        ui.listen.as_ref().ok_or("nothing can be clicked")?;
        ui.inline.as_ref().ok_or("text cannot be laid out")?;
        let controls = ui.controls.as_ref().ok_or("there are no controls")?;
        controls.looks.as_ref().ok_or("buttons have no looks")?;
        Ok(ui.clone())
    },
    ready: ui::initialize,
    ..Patch::BASE
};

/// The detours leave everything alone until `ACTIVE` is set.
static PAGES: Patch<Settings> = Patch {
    name: "The settings page",
    shared: true,
    required: true,
    find: |discord| settings::find(discord.index),
    replacement: &[
        function(|found| found.name, &NAME, name_detour),
        function(|found| found.draw, &DRAW, draw_detour),
        function(|found| found.visible, &VISIBLE, visible_detour),
    ],
    ready: |found| {
        PAGE.store(found.page, Ordering::Release);
        OPEN.store(found.open, Ordering::Release);
        PACKED.store(found.packed, Ordering::Release);
        Ok(())
    },
    ..Patch::BASE
};

pub static PATCHES: &[&dyn AnyPatch] = &[&ELEMENTS, &PAGES, &ui::LISTS];

pub fn install() -> Result<(), String> {
    if cfg!(not(all(
        any(target_os = "linux", target_os = "macos"),
        target_arch = "x86_64"
    ))) {
        return Err(crate::engine::UNSUPPORTED.into());
    }
    engine::put(PATCHES, |discord| discord)?;
    ACTIVE.store(true, Ordering::Release);
    eprintln!(
        "[waveycord] Using native page {}; local staff settings are visible.",
        PAGE.load(Ordering::Acquire)
    );
    Ok(())
}

unsafe extern "C" fn visible_detour(page: u8, flags: u64) -> bool {
    ACTIVE.load(Ordering::Acquire) || unsafe { VISIBLE.wait()(page, flags) }
}

unsafe extern "C" fn name_detour(out: *mut ui::SharedString, page: u8) -> *mut ui::SharedString {
    if ACTIVE.load(Ordering::Acquire) && page == PAGE.load(Ordering::Acquire) {
        unsafe { out.write(ui::SharedString::new("Waveycord")) };
        return out;
    }
    unsafe { NAME.wait()(out, page) }
}

/// Whether `state`, that of the settings being drawn, has our page open.
unsafe fn ours(state: usize) -> bool {
    if state == 0 || !ACTIVE.load(Ordering::Acquire) || !guard::allowed(guard::Part::Page) {
        return false;
    }
    let open = std::ptr::with_exposed_provenance::<u8>(state + OPEN.load(Ordering::Acquire));
    unsafe { open.read() == PAGE.load(Ordering::Acquire) }
}

/// Draws our page above Discord's own.
unsafe extern "C" fn draw_detour(
    out: *mut c_void,
    a1: usize,
    a2: usize,
    a3: usize,
    a4: *mut c_void,
    a5: *const *mut c_void,
) -> *mut c_void {
    unsafe {
        let (state, window, context) = if PACKED.load(Ordering::Acquire) {
            let args = std::ptr::with_exposed_provenance::<[usize; 5]>(a2);
            if args.is_null() {
                return DRAW.wait()(out, a1, a2, a3, a4, a5);
            }
            (
                (*args)[0],
                std::ptr::with_exposed_provenance_mut((*args)[3]),
                std::ptr::with_exposed_provenance::<*mut c_void>((*args)[4]),
            )
        } else {
            (a1, a4, a5)
        };
        if !ours(state) {
            return DRAW.wait()(out, a1, a2, a3, a4, a5);
        }
        let mut native = ui::AnyElement::empty();
        DRAW.wait()((&raw mut native).cast(), a1, a2, a3, a4, a5);
        // The context opens with the app.
        let app = if context.is_null() {
            std::ptr::null_mut()
        } else {
            context.read()
        };
        guard::acting(guard::Part::Page);
        ui::render(out, &raw mut native, window, app);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe extern "C" fn original_visibility(page: u8, flags: u64) -> bool {
        page == 7 && flags == 123
    }

    #[test]
    fn inactive_visibility_preserves_the_original_and_activation_opens_local_pages() {
        VISIBLE.set(original_visibility).unwrap();
        assert!(unsafe { visible_detour(7, 123) });
        assert!(!unsafe { visible_detour(22, 0) });
        ACTIVE.store(true, Ordering::Release);
        assert!(unsafe { visible_detour(22, 0) });
        ACTIVE.store(false, Ordering::Release);
        assert!(!unsafe { visible_detour(22, 0) });
    }
}
