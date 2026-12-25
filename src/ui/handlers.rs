//! What runs when something is clicked or pressed.
use super::{boxes::Div, kit, symbols::SYMBOLS};
use crate::engine::find::ui::Ui as Symbols;
use std::{cell::UnsafeCell, ffi::c_void};

/// An `Rc<dyn Fn(..)>` that lives on: its count never gets to zero.
#[repr(C)]
pub struct Handler {
    pub(crate) counts: UnsafeCell<[usize; 3]>,
    pub(crate) vtable: HandlerVtable,
}

#[repr(C)]
pub(crate) struct HandlerVtable {
    pub(crate) drop: usize,
    pub(crate) size: usize,
    pub(crate) align: usize,
    pub(crate) call: [HandlerFn; 3],
}

/// `call(self, ..)` with up to three arguments, which it may leave unread.
pub(super) type HandlerFn =
    unsafe extern "C" fn(*const c_void, *mut c_void, *mut c_void, *mut c_void);

// SAFETY: only Discord's UI thread touches the counts.
unsafe impl Sync for Handler {}

impl Handler {
    pub const fn new(call: [HandlerFn; 3]) -> Self {
        Self::with_value(call, 0)
    }

    /// `value` is what the handler finds at its `self`.
    pub const fn with_value(call: [HandlerFn; 3], value: usize) -> Self {
        Self {
            counts: UnsafeCell::new([1 << 40, 1 << 40, value]),
            vtable: HandlerVtable {
                drop: 0,
                size: 8,
                align: 8,
                call,
            },
        }
    }

    /// The `Rc`'s two words.
    pub fn boxed(&'static self) -> [usize; 2] {
        [self.counts.get().addr(), (&raw const self.vtable).addr()]
    }
}

/// A press listener's vtable. It is zero-sized, so GPUI neither reads nor frees
/// the data pointer, which carries a number instead.
#[repr(C)]
pub struct PressVtable {
    pub(crate) drop: usize,
    pub(crate) size: usize,
    pub(crate) align: usize,
    pub(crate) call: [PressFn; 3],
}

impl PressVtable {
    pub const fn new(call: PressFn) -> Self {
        Self {
            drop: 0,
            size: 0,
            align: 1,
            call: [call; 3],
        }
    }
}

/// `call(self, &MouseDownEvent, phase, &Hitbox, &mut Window, &mut App)`.
pub type PressFn =
    unsafe extern "C" fn(usize, *const u8, u8, *const c_void, *mut c_void, *mut c_void);

pub(super) static ACTION_PRESS: PressVtable = PressVtable::new(action_press);

/// Calls `vtable` with the non-zero `data` when `div` is pressed.
pub(super) fn listen(
    symbols: &Symbols,
    mut div: Div,
    data: usize,
    vtable: &'static PressVtable,
) -> Div {
    let (Some(style), Some(listen)) = (&symbols.style, &symbols.listen) else {
        return div;
    };
    // SAFETY: `div` is live and owns its interactivity, whose listeners are a
    // `Vec` of two-word boxes laid out `[capacity, pointer, length]`.
    unsafe {
        let Some(interactivity) = style.interactivity(div.0.as_mut_ptr()) else {
            return div;
        };
        let listeners = interactivity.add(listen.listeners).cast::<usize>();
        let vtable = (&raw const *vtable).addr();
        let length = listeners.add(2).read();
        if length == listeners.read() {
            std::mem::transmute::<usize, unsafe extern "C" fn(*mut usize)>(listen.grow)(listeners);
        }
        let slots = listeners.add(1).cast::<*mut [usize; 2]>().read();
        slots.add(length).write([data, vtable]);
        listeners.add(2).write(length + 1);
    }
    div
}

/// Whether the event reached its bubble phase over the pressed element.
pub unsafe fn pressed(phase: u8, hitbox: *const c_void, window: *const c_void) -> bool {
    phase == 0
        && SYMBOLS
            .get()
            .and_then(|symbols| symbols.listen.as_ref())
            .is_some_and(|listen| unsafe {
                std::mem::transmute::<
                    usize,
                    unsafe extern "C" fn(*const c_void, *const c_void) -> bool,
                >(listen.hovered)(hitbox, window)
            })
}

/// A press on what stands for the action before `data`.
pub(super) unsafe extern "C" fn action_press(
    data: usize,
    _event: *const u8,
    phase: u8,
    hitbox: *const c_void,
    window: *mut c_void,
    app: *mut c_void,
) {
    if unsafe { pressed(phase, hitbox, window) } {
        unsafe { kit::run(data - 1, app) };
    }
}
