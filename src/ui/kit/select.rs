//! Discord's dropdown.
use crate::{
    api::{App, http::memory::HEAP},
    engine::find::ui as layout,
    ui::{
        boxes::AnyElement,
        handlers::Handler,
        page::redraw,
        strings::{SharedString, keep},
        symbols::SELECT,
    },
};
use std::{cell::RefCell, ffi::c_void, rc::Rc};

/// What a choice or a text does.
pub type Take = Rc<dyn Fn(&str, &App)>;

thread_local! {
    /// Each dropdown's name, and what a choice of it does.
    static PICKS: RefCell<Vec<(&'static str, Take, &'static Handler)>> =
        const { RefCell::new(Vec::new()) };
}

/// Discord's dropdown named `name`, of `options` by value and label, with `chosen`
/// in it. What is picked goes to `take`, after which our page draws again.
pub fn select<V: AsRef<str>, L: AsRef<str>>(
    name: &str,
    options: &[(V, L)],
    chosen: &str,
    take: Take,
) -> Option<AnyElement> {
    type Step<T> = unsafe extern "C" fn(*mut Scratch, *mut Scratch, *mut T) -> *mut Scratch;
    /// `Option<SharedString>` without one.
    const NO_TEXT: u8 = 0xFF;
    let found = SELECT.get()?;
    let heap = HEAP.get()?;
    let id = keep(name);
    let at = PICKS.with_borrow_mut(|picks| {
        if let Some(at) = picks.iter().position(|(known, ..)| *known == id) {
            picks[at].1 = take;
            return at;
        }
        let at = picks.len();
        let handler = Box::leak(Box::new(Handler::with_value([picked; 3], at)));
        picks.push((id, take, handler));
        at
    });
    let handler = PICKS.with_borrow(|picks| picks[at].2);
    let (mut first, mut second) = (Scratch::new(), Scratch::new());
    let mut element = AnyElement::empty();
    // SAFETY: Discord's own builders in the order it calls them, each moving what it
    // is given into a buffer larger than its type. The list comes from the allocator
    // that Discord frees it with, and holds as many options as it says.
    unsafe {
        let list = heap.room::<u64>(options.len() * found.option_size / size_of::<u64>());
        let option = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut c_void, *mut [usize; 3], *mut SharedString) -> *mut c_void,
        >(found.option);
        for (at, (value, label)) in options.iter().enumerate() {
            let place = list.byte_add(at * found.option_size);
            // A `String`, which it copies and then frees. One that owns no room is left
            // alone, where a `SharedString`'s tag would pass for room to free.
            let value = keep(value.as_ref());
            let mut value = [0, value.as_ptr().expose_provenance(), value.len()];
            let mut label = SharedString::new(keep(label.as_ref()));
            option(place.cast(), &mut value, &mut label);
        }
        let new = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut Scratch, *const u8, usize) -> *mut Scratch,
        >(found.new);
        new(&mut first, id.as_ptr(), id.len());
        let mut options = [options.len(), list.expose_provenance(), options.len()];
        crate::engine::patch::fn_at::<Step<[usize; 3]>>(found.options)(
            &mut second,
            &mut first,
            &mut options,
        );
        let mut value = SharedString::new(keep(chosen));
        if chosen.is_empty() {
            value.tag = NO_TEXT;
        }
        crate::engine::patch::fn_at::<Step<SharedString>>(found.chosen)(
            &mut first,
            &mut second,
            &mut value,
        );
        first.put(found.handler, handler.boxed());
        let into_any = crate::engine::patch::fn_at::<
            unsafe extern "C" fn(*mut AnyElement, *mut Scratch) -> *mut AnyElement,
        >(found.into_any);
        into_any(&mut element, &mut first);
    }
    Some(element)
}

#[repr(C, align(16))]
struct Scratch([u8; layout::SCRATCH]);

impl Scratch {
    const fn new() -> Self {
        Self([0; layout::SCRATCH])
    }

    /// Writes `value` over a default that owns nothing.
    fn put<T>(&mut self, at: usize, value: T) {
        assert!(at + size_of::<T>() <= self.0.len());
        // SAFETY: within the buffer.
        unsafe {
            self.0
                .as_mut_ptr()
                .add(at)
                .cast::<T>()
                .write_unaligned(value)
        };
    }
}

/// `call(self, value, window, app)` of a dropdown, whose place is at `self`.
unsafe extern "C" fn picked(
    at: *const c_void,
    value: *mut c_void,
    _window: *mut c_void,
    app: *mut c_void,
) {
    let _ = std::panic::catch_unwind(|| {
        // SAFETY: the value the handler was made with, and a live text.
        let (at, value) = unsafe {
            let value = &*value.cast::<SharedString>();
            (at.cast::<usize>().read(), value.read())
        };
        let take = PICKS.with_borrow(|picks| picks.get(at).map(|(_, take, _)| take.clone()));
        if let Some(take) = take {
            take(&value, &unsafe { App::new(app) });
        }
    });
    unsafe { redraw(app) };
}
