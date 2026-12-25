//! Asks for text in Discord's own modal, with its text field and button, over User
//! Settings.
mod dialog;
mod field;
mod keys;

use crate::{
    api::{App, messages},
    engine::{find::modal::Modals, hook},
    guard,
    ui::AnyElement,
};
use dialog::layer_detour;
use field::{Entity, FILL, OPEN, VIEW};
pub use field::{kept_field, refill};
use keys::escape;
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

struct Symbols {
    found: Modals,
    /// The methods of what Escape runs: like those of Discord's own closure, but
    /// with our call and nothing to drop.
    escape: Option<[usize; 6]>,
}

#[repr(C, align(16))]
struct Scratch([u8; 0x800]);

/// The app and the weak handle of the field it is a context of.
#[repr(C)]
struct Context {
    app: *mut c_void,
    weak: Entity,
}

static SYMBOLS: OnceLock<Symbols> = OnceLock::new();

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

pub(super) fn install(found: Modals) -> Result<(), String> {
    let escape = found.escape.as_ref().map(|stack| {
        let call = escape as *const () as usize;
        let methods = std::ptr::with_exposed_provenance::<[usize; 3]>(stack.methods);
        // SAFETY: the table that was found, in the mapped program.
        let [_, size, align] = unsafe { methods.read() };
        [0, size, align, call, call, call]
    });
    let layer = found.layer;
    let _ = SYMBOLS.set(Symbols { found, escape });
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // layer's render does.
    unsafe {
        let original = hook::entry(layer, layer_detour as *const () as usize)?;
        let _ = LAYER.set(std::mem::transmute::<usize, LayerFn>(original));
    }
    Ok(())
}

/// Opens a dialog for `prompt` over the settings.
pub fn ask(prompt: Prompt, app: &App) {
    OPEN.set(Some(prompt));
    FILL.set(true);
    unsafe { messages::redraw(VIEW.get(), app.as_ptr()) };
}
