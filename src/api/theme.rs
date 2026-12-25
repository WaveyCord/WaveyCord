//! Gives a part of what is drawn other theme colors, as a stylesheet does by setting
//! CSS variables on an element. The names are the same as on the web, without `--`.
use crate::engine::{find::theme::Theme, hook};
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    sync::OnceLock,
};

/// A color of the theme, by the first name that it has, or else a fixed one as
/// `0xRRGGBBAA`: `var(--name, #rrggbb)`.
#[derive(Clone, Copy)]
pub struct Var(pub &'static str, pub u32);

/// Which colors to set, and to what.
pub type Tint = &'static [(&'static str, Var)];

type ColorsFn = unsafe extern "C" fn(*const c_void) -> *const u32;
type ColorFn = unsafe extern "C" fn(*mut u32, *const u8, usize) -> *mut u32;

struct Found {
    colors: ColorsFn,
    color: ColorFn,
    count: usize,
}

/// Colors that were given out with a tint.
struct Tinted {
    tint: Tint,
    from: *const u32,
    /// What they were before, to tell when the theme has changed.
    before: Vec<u32>,
    colors: &'static [u32],
}

static FOUND: OnceLock<Found> = OnceLock::new();

thread_local! {
    static TINT: Cell<Option<Tint>> = const { Cell::new(None) };
    /// The colors that were last given out.
    static LAST: Cell<*const u32> = const { Cell::new(std::ptr::null()) };
    static TINTED: RefCell<Vec<Tinted>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn install(found: Theme) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour has the signature of
    // what it takes the place of.
    unsafe {
        let original = hook::entry(found.colors, colors_detour as *const () as usize)?;
        let _ = FOUND.set(Found {
            colors: std::mem::transmute::<usize, ColorsFn>(original),
            color: std::mem::transmute::<usize, ColorFn>(found.color),
            count: found.size / size_of::<u32>(),
        });
    }
    Ok(())
}

pub fn ready() -> bool {
    FOUND.get().is_some()
}

/// The theme's color `name`, as `0xRRGGBBAA`.
///
/// # Safety
/// Something of Discord's was drawn just before on this thread, so that the colors it
/// used are still there.
pub unsafe fn color(name: &str) -> Option<u32> {
    let found = FOUND.get()?;
    let colors = LAST.get();
    if colors.is_null() {
        return None;
    }
    // SAFETY: only gives a place in the colors, which is only read.
    let at = unsafe { (found.color)(colors.cast_mut(), name.as_ptr(), name.len()) };
    (!at.is_null()).then(|| unsafe { at.read() })
}

/// Runs `draw`, for which the theme has the colors of `tint`.
pub fn with<R>(tint: Option<Tint>, draw: impl FnOnce() -> R) -> R {
    /// Puts back what was there, also when `draw` panics.
    struct Outer(Option<Tint>);
    impl Drop for Outer {
        fn drop(&mut self) {
            TINT.set(self.0);
        }
    }
    let _outer = Outer(TINT.replace(tint));
    draw()
}

unsafe extern "C" fn colors_detour(theme: *const c_void) -> *const u32 {
    let found = FOUND.wait();
    let colors = unsafe { (found.colors)(theme) };
    let _ = LAST.try_with(|last| last.set(colors));
    match TINT.try_with(Cell::get) {
        Ok(Some(tint)) if !colors.is_null() => {
            std::panic::catch_unwind(|| unsafe { tinted(found, tint, colors) }).unwrap_or(colors)
        }
        _ => colors,
    }
}

/// `colors` with `tint`, made once for each theme.
///
/// # Safety
/// `colors` are live ones of Discord's.
unsafe fn tinted(found: &Found, tint: Tint, colors: *const u32) -> *const u32 {
    /// Far more themes than are shown at once.
    const MOST: usize = 32;
    let now = unsafe { std::slice::from_raw_parts(colors, found.count) };
    TINTED.with_borrow_mut(|known| {
        let same = |it: &Tinted| std::ptr::eq(it.tint, tint) && it.from == colors;
        if let Some(at) = known.iter().position(same) {
            if known[at].before == now {
                return known[at].colors.as_ptr();
            }
            known.remove(at);
        }
        let mut set = now.to_vec();
        let mut color = |name: &str| {
            // SAFETY: a copy as large as the colors, which it gives a place in.
            let at = unsafe { (found.color)(set.as_mut_ptr(), name.as_ptr(), name.len()) };
            (!at.is_null()).then_some(at)
        };
        let values = tint.iter().map(|(name, Var(from, fixed))| {
            let value = color(from).map_or(*fixed, |at| unsafe { at.read() });
            (*name, value)
        });
        for (name, value) in values.collect::<Vec<_>>() {
            // What the theme does not have is not drawn either.
            if let Some(at) = color(name) {
                unsafe { at.write(value) };
            }
        }
        if known.len() >= MOST {
            known.clear();
        }
        // Kept for good, as what is being drawn may still look at it.
        let colors_now = &*Box::leak(set.into_boxed_slice());
        known.push(Tinted {
            tint,
            from: colors,
            before: now.to_vec(),
            colors: colors_now,
        });
        colors_now.as_ptr()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Discord's lookup, for a theme of `a` and `b`.
    unsafe extern "C" fn color(colors: *mut u32, name: *const u8, length: usize) -> *mut u32 {
        match unsafe { std::slice::from_raw_parts(name, length) } {
            b"a" => colors,
            b"b" => unsafe { colors.add(1) },
            _ => std::ptr::null_mut(),
        }
    }

    unsafe extern "C" fn colors(_: *const c_void) -> *const u32 {
        std::ptr::null()
    }

    #[test]
    fn a_tint_sets_only_what_it_names_and_follows_the_theme() {
        static TINT: Tint = &[
            ("a", Var("b", 9)),
            ("b", Var("gone", 7)),
            ("gone", Var("a", 1)),
        ];
        let found = Found {
            colors,
            color,
            count: 3,
        };
        let mut theme = [1, 2, 3];
        let read = |theme: &[u32; 3]| unsafe {
            std::slice::from_raw_parts(tinted(&found, TINT, theme.as_ptr()), 3).to_vec()
        };
        // Values are the theme's own, not ones that were just set.
        assert_eq!(read(&theme), [2, 7, 3]);
        assert_eq!(theme, [1, 2, 3]);
        theme[1] = 5;
        assert_eq!(read(&theme), [5, 7, 3]);
    }

    #[test]
    fn a_tint_ends_with_what_it_is_for() {
        static OUTER: Tint = &[];
        with(Some(OUTER), || {
            with(None, || assert!(TINT.get().is_none()));
            assert!(TINT.get().is_some());
        });
        assert!(TINT.get().is_none());
    }
}
