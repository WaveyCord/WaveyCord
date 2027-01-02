//! Has a click on Discord's "(edited)" do something.
use super::{Borrowed, LabelFn, Node};
use crate::{
    api::{App, messages},
    engine::find::edited::{Clicks, MAX_COMMAND},
};
use std::{
    ffi::c_void,
    sync::{Once, OnceLock},
};

/// Runs for the message with this id.
pub type Pressed = fn(message: u64, app: &App);

/// `click(node, &command) -> node`.
type ClickFn = unsafe extern "C" fn(Node, *mut u8) -> Node;

pub(super) static LABEL: OnceLock<LabelFn> = OnceLock::new();
static CLICK: OnceLock<(ClickFn, [u64; 2])> = OnceLock::new();
static PRESSED: OnceLock<(fn() -> bool, Pressed)> = OnceLock::new();

/// What a press of it goes by, among those of the buttons over messages.
pub(in crate::api) const EDITED: &str = "waveycord-edited";

/// Has a click on "(edited)" run `pressed` while `wanted` says so.
pub fn on_edited(wanted: fn() -> bool, pressed: Pressed) {
    let _ = PRESSED.set((wanted, pressed));
}

pub(in crate::api) fn pressed(message: u64, app: &App) {
    static PRESSED_ONCE: Once = Once::new();
    PRESSED_ONCE.call_once(|| eprintln!("[waveycord] \"(edited)\" was clicked."));
    if let Some((_, pressed)) = PRESSED.get() {
        pressed(message, app);
    }
}

pub(super) fn ready(clicks: Option<Clicks>) {
    if let Some(found) = clicks {
        // SAFETY: the function that was found, in the mapped program.
        let click = unsafe { crate::engine::patch::fn_at::<ClickFn>(found.click) };
        let _ = CLICK.set((click, found.tags));
        messages::commands(found.tags, found.tag_mask);
    }
}

/// Discord's own label only: those of earlier texts are made with [`LABEL`].
pub(super) unsafe extern "C" fn label_detour(
    about: *const Borrowed,
    again: *const Borrowed,
    settings: *const c_void,
) -> Node {
    let node = unsafe { LABEL.wait()(about, again, settings) };
    let (Some((click, tags)), Some((wanted, _))) = (CLICK.get(), PRESSED.get()) else {
        return node;
    };
    let Some(message) = messages::drawing().filter(|_| wanted()) else {
        return node;
    };
    static SHOWN: Once = Once::new();
    SHOWN.call_once(|| eprintln!("[waveycord] \"(edited)\" takes clicks."));
    let mut command = [0_u64; MAX_COMMAND / 8];
    [command[0], command[1]] = *tags;
    command[2] = messages::command_of(message.id, EDITED);
    // SAFETY: a live node, which it takes over and gives back, and a zero-filled buffer
    // at least as large as Discord's command, which owns nothing.
    unsafe { click(node, command.as_mut_ptr().cast()) }
}
