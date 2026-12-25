//! Adds buttons to the bar that messages are typed in, before its emoji button.
//!
//! Discord has a function for each button there, which gives an element or nothing.
//! That of the emoji button gives ours along with its own.
use super::{
    App, mana_icon,
    messages::{self, ViewId},
};
use crate::{
    engine::hook,
    guard,
    ui::{self, AnyElement},
};
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

/// `button(out, bar, state, window, context) -> out`.
type DrawFn = unsafe extern "C" fn(
    *mut AnyElement,
    *mut c_void,
    *const c_void,
    *mut c_void,
    *const *mut c_void,
) -> *mut AnyElement;

#[derive(Clone, Copy)]
pub struct Button {
    pub id: &'static str,
    /// How it looks for now. `None` leaves it out.
    pub look: fn() -> Option<Look>,
    pub click: fn(&App),
}

pub struct Look {
    /// The name of a Mana icon.
    pub icon: &'static str,
    pub label: &'static str,
    /// Whether what it switches is on, which fills it.
    pub on: bool,
    /// What is under way, shown beside it until there is nothing.
    pub status: Option<&'static str>,
}

static BUTTONS: RwLock<Vec<Button>> = RwLock::new(Vec::new());
static DRAW: OnceLock<DrawFn> = OnceLock::new();

thread_local! {
    /// The view that the bar was last drawn in.
    static BAR: Cell<Option<ViewId>> = const { Cell::new(None) };
}

pub fn add_button(button: Button) {
    BUTTONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(button);
}

pub(super) fn install(found: usize) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // located function does and forwards it.
    unsafe {
        let original = hook::entry(found, draw_detour as *const () as usize)?;
        let _ = DRAW.set(std::mem::transmute::<usize, DrawFn>(original));
    }
    Ok(())
}

unsafe extern "C" fn draw_detour(
    out: *mut AnyElement,
    bar: *mut c_void,
    state: *const c_void,
    window: *mut c_void,
    context: *const *mut c_void,
) -> *mut AnyElement {
    let given = unsafe { DRAW.wait()(out, bar, state, window, context) };
    // SAFETY: an element starts with its address, and there being none with zero.
    let shown = unsafe { out.cast::<usize>().read() } != 0;
    if shown && !context.is_null() && guard::allowed(guard::Part::Composer) {
        let _ = std::panic::catch_unwind(|| unsafe { add(out, window, context.read()) });
    }
    given
}

/// Puts the plugins' buttons before the element in `out`.
unsafe fn add(out: *mut AnyElement, window: *mut c_void, app: *mut c_void) {
    BAR.set(unsafe { messages::current_view(window.cast()) });
    let buttons = BUTTONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let looks = buttons
        .into_iter()
        .filter_map(|button| Some((button, (button.look)()?)))
        .filter(|(_, look)| mana_icon(look.icon).is_some())
        .collect::<Vec<_>>();
    if looks.is_empty() {
        return;
    }
    guard::acting(guard::Part::Composer);
    // SAFETY: a live element, on the render thread.
    unsafe { ui::beside(out, &looks, clicked) };
    if looks.iter().any(|(_, look)| look.status.is_some()) {
        unsafe { messages::next_frame(window, app) };
    }
}

/// Runs a button's click, then draws the bar again.
fn clicked(click: fn(&App), app: &App) {
    click(app);
    unsafe { messages::redraw(BAR.get(), app.as_ptr()) };
}
