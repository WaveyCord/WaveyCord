//! What closes or saves it.
use super::{
    SYMBOLS, Scratch,
    field::{FIELD, OPEN, VIEW, text},
};
use crate::{
    api::{App, messages},
    engine::{
        find::modal::{self, Escape},
        patch::Patch,
    },
    ui::{self, Handler},
};
use std::{ffi::c_void, sync::OnceLock};

pub(super) static SAVE: Handler = Handler::new([save; 3]);

pub(super) static CLOSE: Handler = Handler::new([close; 3]);

pub(super) unsafe fn dismiss(app: *mut c_void) {
    if OPEN.take().is_some() {
        unsafe { messages::redraw(VIEW.get(), app) };
    }
}

/// The stack, and the methods of what Escape runs: like those of Discord's own closure, but
/// with our call and nothing to drop.
static STACK: OnceLock<(Escape, [usize; 6])> = OnceLock::new();

/// Without this, Escape closes the settings along with the dialog.
pub(crate) static PATCH: Patch<Escape> = Patch {
    name: "Escape in modals",
    shared: true,
    find: |discord| modal::escape(discord.index),
    ready: |stack| {
        let call = escape as *const () as usize;
        let methods = std::ptr::with_exposed_provenance::<[usize; 3]>(stack.methods);
        // SAFETY: the table that was found, in the mapped program.
        let [_, size, align] = unsafe { methods.read() };
        let _ = STACK.set((stack, [0, size, align, call, call, call]));
        Ok(())
    },
    ..Patch::BASE
};

/// Has Escape close the dialog before the settings, for this frame.
pub(super) unsafe fn on_escape(window: *mut c_void, app: *mut c_void) {
    const NAME: &str = "waveycord-prompt";
    let Some((stack, methods)) = STACK.get() else {
        return;
    };
    let mut config = Scratch::new();
    let closure = Scratch::new();
    // SAFETY: Discord's builder fills the config and copies the closure, which
    // ours never reads, into an `Rc`. Both buffers are larger than either.
    unsafe {
        let build: unsafe extern "C" fn(*mut Scratch, *const u8, usize, u8, *const Scratch) =
            std::mem::transmute(stack.entry);
        build(&mut config, NAME.as_ptr(), NAME.len(), stack.kind, &closure);
        let words = config.0.as_mut_ptr().cast::<usize>();
        let slot = (0..config.0.len() / 8).find(|&at| words.add(at).read() == stack.methods);
        // Without the slot nothing registers, and Escape closes the settings.
        let Some(slot) = slot else { return };
        words.add(slot).write((&raw const *methods).addr());
        let register: unsafe extern "C" fn(*mut Scratch, *mut c_void, *mut c_void) =
            std::mem::transmute(stack.join);
        register(&mut config, window, app);
    }
}

pub(super) unsafe extern "C" fn escape(
    _data: *const c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    unsafe { dismiss(app) };
}

/// The modal's close button, `call(self, window, app)`.
pub(super) unsafe extern "C" fn close(
    _data: *const c_void,
    _window: *mut c_void,
    app: *mut c_void,
    _unused: *mut c_void,
) {
    unsafe { dismiss(app) };
}

/// The Save button, `call(self, event, window, app)`.
pub(super) unsafe extern "C" fn save(
    _data: *const c_void,
    _event: *mut c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    let Some(text) = SYMBOLS
        .get()
        .and_then(|symbols| unsafe { text(&symbols.field, FIELD.get()?, app) })
    else {
        return;
    };
    let Some(prompt) = OPEN.take() else {
        return;
    };
    unsafe {
        (prompt.save)(&text, &App::new(app));
        messages::redraw(VIEW.get(), app);
        ui::redraw(app);
    }
}
