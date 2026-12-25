//! Draws messages again.
use super::{
    FOUND,
    seen::{SEEN, view},
};
use std::{
    collections::HashSet,
    ffi::c_void,
    sync::{Mutex, PoisonError},
};

pub(super) type NotifyFn = unsafe extern "C" fn(*mut c_void, u32, u32);

/// Messages to draw again, which only the render thread can do.
pub(super) static CHANGED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// The users whose messages need to be drawn again.
pub(super) static CHANGED_BY: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// A GPUI view's `(generation, index)`.
pub type ViewId = (u32, u32);

/// The view `window` is drawing, as `(generation, index)`, to redraw it later.
///
/// # Safety
/// `window` is null or the live window of the current render.
pub unsafe fn current_view(window: *const u8) -> Option<ViewId> {
    let found = FOUND.get()?;
    if window.is_null() {
        return None;
    }
    // SAFETY: the locator decoded the live window's stack of views being drawn.
    unsafe {
        let stack = window.add(found.drawing).cast::<*const (u32, u32)>().read();
        let len = window
            .add(found.drawing + size_of::<usize>())
            .cast::<usize>()
            .read();
        (!stack.is_null() && len > 0).then(|| stack.add(len - 1).read())
    }
}

/// Has the view being drawn drawn again on the next frame.
///
/// # Safety
/// Both are the live ones of the current render.
pub unsafe fn next_frame(window: *mut c_void, app: *mut c_void) {
    let Some(found) = FOUND.get().filter(|_| !window.is_null()) else {
        return;
    };
    // SAFETY: a view named while one is drawn is drawn the next time the window
    // is, which the second call sees to.
    unsafe {
        redraw(current_view(window.cast()), app);
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(found.animate)(window);
    }
}

/// Has the message `id` drawn again soon. This may be called on any thread.
pub fn changed(id: u64) {
    let mut changed = CHANGED.lock().unwrap_or_else(PoisonError::into_inner);
    changed.push(id);
}

/// Has the messages of `users` drawn again soon. This may be called on any thread.
pub fn changed_by(users: Vec<u64>) {
    /// Far more than have messages in view; past that, their next drawing has to do.
    const MOST: usize = 4096;
    let mut changed = CHANGED_BY.lock().unwrap_or_else(PoisonError::into_inner);
    if changed.len() < MOST {
        changed.extend(users);
    }
}

/// Draws the messages that [`changed`] again.
///
/// # Safety
/// Both are the live ones of the current render.
pub(super) unsafe fn redraw_changed(window: *mut c_void, app: *mut c_void) {
    let mut changed = std::mem::take(&mut *CHANGED.lock().unwrap_or_else(PoisonError::into_inner));
    let users = std::mem::take(&mut *CHANGED_BY.lock().unwrap_or_else(PoisonError::into_inner));
    if !users.is_empty() {
        let users = users.iter().map(u64::to_string).collect::<HashSet<_>>();
        SEEN.with_borrow(|seen| {
            let messages = seen.values().filter_map(|seen| seen.message.as_ref());
            let theirs = messages.filter(|message| {
                let author = message.json["author"]["id"].as_str();
                author.is_some_and(|author| users.contains(author))
            });
            changed.extend(theirs.map(|message| message.id));
        });
    }
    if changed.is_empty() || window.is_null() {
        return;
    }
    for id in changed {
        unsafe { redraw(view(id), app) };
    }
    // SAFETY: as in [`next_frame`].
    unsafe {
        std::mem::transmute::<usize, unsafe extern "C" fn(*mut c_void)>(FOUND.wait().animate)(
            window,
        );
    }
}

/// Draws every view that lately drew a message again.
///
/// # Safety
/// As for [`redraw`].
pub(in crate::api) unsafe fn redraw_all(app: *mut c_void) {
    let views = SEEN.with_borrow(|seen| {
        seen.values()
            .filter_map(|seen| seen.view)
            .collect::<HashSet<_>>()
    });
    for view in views {
        unsafe { redraw(Some(view), app) };
    }
}

/// Draws `view` again.
///
/// # Safety
/// `app` is null or the live `&mut App` GPUI hands a listener.
pub unsafe fn redraw(view: Option<ViewId>, app: *mut c_void) {
    if let (Some(found), Some((generation, index))) = (FOUND.get(), view)
        && !app.is_null()
    {
        unsafe {
            std::mem::transmute::<usize, NotifyFn>(found.notify)(app, generation, index);
        }
    }
}
