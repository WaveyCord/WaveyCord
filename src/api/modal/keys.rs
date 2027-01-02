//! What closes or saves it.
use super::{
    SYMBOLS, Scratch,
    field::{FIELD, OPEN, text},
    redraw,
};
use crate::{
    api::App,
    engine::{
        find::modal::{self, Escape},
        patch::Patch,
    },
    ui::{self, Handler, kit},
};
use std::{ffi::c_void, sync::OnceLock};

pub(super) static SAVE: Handler = Handler::new([save; 3]);

pub(super) static CLOSE: Handler = Handler::new([close; 3]);

pub(super) unsafe fn dismiss(app: *mut c_void) {
    if OPEN.take().is_some() || kit::close() {
        unsafe { redraw(app) };
    }
}

static STACK: OnceLock<Escape> = OnceLock::new();

/// Without this, Escape closes the settings along with what is open in them.
pub(crate) static PATCH: Patch<Escape> = Patch {
    name: "Escape in modals",
    shared: true,
    find: |discord| modal::escape(discord.index),
    ready: |stack| {
        let _ = STACK.set(stack);
        Ok(())
    },
    ..Patch::BASE
};

/// `run(self, window, app)`.
type Run = unsafe extern "C" fn(*const c_void, *mut c_void, *mut c_void);

/// Something of ours in the settings, which Escape closes before them.
pub(super) struct Closer {
    name: &'static str,
    run: Run,
    /// Those of Discord's own closure, but with `run` and nothing to drop.
    methods: OnceLock<[usize; 6]>,
}

impl Closer {
    const fn new(name: &'static str, run: Run) -> Self {
        Self {
            name,
            run,
            methods: OnceLock::new(),
        }
    }

    /// Has Escape run it, for as long as this is called whenever the view draws.
    ///
    /// # Safety
    /// Both are those of a live render, on its thread.
    pub(super) unsafe fn join(&'static self, window: *mut c_void, app: *mut c_void) {
        let Some(stack) = STACK.get() else {
            return;
        };
        let methods = self.methods.get_or_init(|| {
            let methods = std::ptr::with_exposed_provenance::<[usize; 3]>(stack.methods);
            // SAFETY: the table that was found, in the mapped program.
            let [_, size, align] = unsafe { methods.read() };
            let run = self.run as *const () as usize;
            [0, size, align, run, run, run]
        });
        let mut config = Scratch::new();
        let closure = Scratch::new();
        // SAFETY: Discord's builder fills the config and copies the closure, which
        // ours never reads, into an `Rc`. Both buffers are larger than either.
        unsafe {
            let build = crate::engine::patch::fn_at::<
                unsafe extern "C" fn(*mut Scratch, *const u8, usize, u8, *const Scratch),
            >(stack.entry);
            let (name, length) = (self.name.as_ptr(), self.name.len());
            build(&mut config, name, length, stack.kind, &closure);
            let words = config.0.as_mut_ptr().cast::<usize>();
            let slot = (0..config.0.len() / 8).find(|&at| words.add(at).read() == stack.methods);
            // Without the slot nothing registers, and Escape closes the settings.
            let Some(slot) = slot else { return };
            words.add(slot).write(methods.as_ptr().addr());
            let register = crate::engine::patch::fn_at::<
                unsafe extern "C" fn(*mut Scratch, *mut c_void, *mut c_void),
            >(stack.join);
            register(&mut config, window, app);
        }
    }
}

pub(super) static DIALOG: Closer = Closer::new("waveycord-prompt", escape);

unsafe extern "C" fn escape(_data: *const c_void, _window: *mut c_void, app: *mut c_void) {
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
        ui::redraw(app);
    }
}
