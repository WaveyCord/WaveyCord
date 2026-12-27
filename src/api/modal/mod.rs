//! Discord's own modal over User Settings, for a plugin's settings or to ask for text.
mod dialog;
mod field;
mod keys;

use crate::{
    api::{App, messages},
    engine::{
        find::modal::{self, Modals},
        patch::{Patch, function},
    },
    guard,
    ui::AnyElement,
};
use dialog::layer_detour;
pub use dialog::{Small, small_fields};
use field::{Entity, FILL, OPEN, VIEW};
pub use field::{kept_field, refill};
pub(crate) use keys::PATCH as ESCAPE;
use std::{ffi::c_void, sync::OnceLock};

/// `render(out, layer, window, context) -> out`.
type LayerFn = unsafe extern "C" fn(
    *mut AnyElement,
    *mut c_void,
    *mut c_void,
    *const *mut c_void,
) -> *mut AnyElement;

/// What to ask for.
pub struct Prompt {
    pub title: &'static str,
    pub description: &'static str,
    /// What the field starts with.
    pub value: String,
    /// Takes the text once Save is pressed.
    pub save: Save,
}

pub type Save = Box<dyn Fn(&str, &App)>;

#[repr(C, align(16))]
struct Scratch([u8; 0x800]);

/// The app and the weak handle of the field it is a context of.
#[repr(C)]
struct Context {
    app: *mut c_void,
    weak: Entity,
}

static SYMBOLS: OnceLock<Modals> = OnceLock::new();

static LAYER: OnceLock<LayerFn> = OnceLock::new();

impl Scratch {
    const fn new() -> Self {
        Self([0; 0x800])
    }

    /// Writes `value` over a default that owns nothing.
    fn put<T>(&mut self, at: usize, value: T) {
        assert!(at + size_of::<T>() <= self.0.len());
        unsafe {
            self.0
                .as_mut_ptr()
                .add(at)
                .cast::<T>()
                .write_unaligned(value)
        };
    }
}

pub fn ready() -> bool {
    LAYER.get().is_some() && guard::allowed(guard::Part::Modal)
}

pub(crate) static PATCH: Patch<Modals> = Patch {
    name: "Modals",
    shared: true,
    find: |discord| modal::find(discord.index, discord.ui()?),
    replacement: &[function(|found| found.layer, &LAYER, layer_detour)],
    ready: |found| {
        let _ = SYMBOLS.set(found);
        Ok(())
    },
    ..Patch::BASE
};

/// Draws what is over the settings again.
///
/// # Safety
/// `app` is null or the live app GPUI hands a listener.
pub unsafe fn redraw(app: *mut c_void) {
    unsafe { messages::redraw(VIEW.get(), app) };
}

/// Opens a dialog for `prompt` over the settings.
pub fn ask(prompt: Prompt, app: &App) {
    OPEN.set(Some(prompt));
    FILL.set(true);
    unsafe { redraw(app.as_ptr()) };
}
