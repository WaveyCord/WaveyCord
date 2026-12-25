//! Opens the staff-only settings pages locally, and draws ours in the place of
//! one of them.
use crate::{
    engine::{find, hook, image::Image, index::Index},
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
/// `draw(out, span, &[state, data, methods, window, context]) -> out`.
type DrawFn = unsafe extern "C" fn(*mut c_void, u32, *const [usize; 5]) -> *mut c_void;
type VisibilityFn = unsafe extern "C" fn(u8, u64) -> bool;

static ACTIVE: AtomicBool = AtomicBool::new(false);
static PAGE: AtomicU8 = AtomicU8::new(0);
/// Where the settings keep the number of the open page.
static OPEN: AtomicUsize = AtomicUsize::new(0);
static NAME: OnceLock<NameFn> = OnceLock::new();
static DRAW: OnceLock<DrawFn> = OnceLock::new();
static VISIBLE: OnceLock<VisibilityFn> = OnceLock::new();

pub fn install() -> Result<(), String> {
    if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
        return Err(crate::engine::UNSUPPORTED.into());
    }
    let index = Index::new(Image::loaded()?)?;
    let (found, elements, select) = std::thread::scope(|scope| {
        let elements = scope.spawn(|| find::ui::find(&index));
        let select = scope.spawn(|| find::select::find(&index));
        let found = find::settings::find(&index);
        (
            found,
            elements.join().expect("looking up elements panicked"),
            select.join().expect("looking up the dropdown panicked"),
        )
    });
    let found = found?;
    ui::initialize(elements?)?;
    match select {
        Ok(select) => ui::set_select(select),
        Err(error) => eprintln!("[waveycord] Dropdowns unavailable on this build: {error}"),
    }
    PAGE.store(found.page, Ordering::Release);
    OPEN.store(found.open, Ordering::Release);
    // SAFETY: Discord's threads have not started. Each detour has the ABI of the
    // function it takes, and leaves it alone until `ACTIVE` is set.
    unsafe {
        let name = hook::entry(found.name, name_detour as *const () as usize)?;
        let _ = NAME.set(std::mem::transmute::<usize, NameFn>(name));
        let draw = hook::entry(found.draw, draw_detour as *const () as usize)?;
        let _ = DRAW.set(std::mem::transmute::<usize, DrawFn>(draw));
        let visible = hook::entry(found.visible, visible_detour as *const () as usize)?;
        let _ = VISIBLE.set(std::mem::transmute::<usize, VisibilityFn>(visible));
    }
    ACTIVE.store(true, Ordering::Release);
    eprintln!(
        "[waveycord] Using native page {}; local staff settings are visible.",
        found.page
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
    span: u32,
    args: *const [usize; 5],
) -> *mut c_void {
    unsafe {
        if args.is_null() || !ours((*args)[0]) {
            return DRAW.wait()(out, span, args);
        }
        let mut native = ui::AnyElement::empty();
        DRAW.wait()((&raw mut native).cast(), span, args);
        let window = std::ptr::with_exposed_provenance_mut((*args)[3]);
        // The context opens with the app.
        let context = std::ptr::with_exposed_provenance::<*mut c_void>((*args)[4]);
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
