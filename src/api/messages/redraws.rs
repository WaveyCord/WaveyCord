//! Draws messages again.
use super::{
    FOUND,
    seen::{SEEN, view},
};
use std::{
    collections::HashSet,
    ffi::c_void,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

pub(super) type NotifyFn = unsafe extern "C" fn(*mut c_void, u32, u32);

/// Fast check so idle row renders skip both change mutexes.
static HAS_CHANGES: AtomicBool = AtomicBool::new(false);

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
        crate::engine::patch::fn_at::<unsafe extern "C" fn(*mut c_void)>(found.animate)(window);
    }
}

/// Has the message `id` drawn again soon. This may be called on any thread.
pub fn changed(id: u64) {
    const MOST: usize = 4096;
    let mut changed = CHANGED.lock().unwrap_or_else(PoisonError::into_inner);
    if changed.len() < MOST {
        changed.push(id);
        HAS_CHANGES.store(true, Ordering::Release);
    }
}

/// Has the messages of `users` drawn again soon. This may be called on any thread.
pub fn changed_by(users: Vec<u64>) {
    /// Far more than have messages in view; past that, their next drawing has to do.
    const MOST: usize = 4096;
    let mut changed = CHANGED_BY.lock().unwrap_or_else(PoisonError::into_inner);
    if changed.len() < MOST {
        changed.extend(users);
        HAS_CHANGES.store(true, Ordering::Release);
    }
}

/// Deduplicates views for a batch of changed message ids so `notify` runs once per view.
fn unique_views(ids: &[u64], lookup: impl Fn(u64) -> Option<ViewId>) -> HashSet<ViewId> {
    ids.iter().filter_map(|&id| lookup(id)).collect()
}

/// Draws the messages that [`changed`] again.
///
/// # Safety
/// Both are the live ones of the current render.
pub(super) unsafe fn redraw_changed(window: *mut c_void, app: *mut c_void) {
    if !HAS_CHANGES.swap(false, Ordering::AcqRel) {
        return;
    }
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
    for view in unique_views(&changed, view) {
        unsafe { redraw(Some(view), app) };
    }
    // SAFETY: as in [`next_frame`].
    unsafe {
        crate::engine::patch::fn_at::<unsafe extern "C" fn(*mut c_void)>(FOUND.wait().animate)(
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
            crate::engine::patch::fn_at::<NotifyFn>(found.notify)(app, generation, index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_views_deduplicates_and_skips_missing() {
        let views = unique_views(&[1, 2, 3, 4], |id| match id {
            1 | 2 => Some((1, 7)),
            3 => Some((2, 9)),
            _ => None,
        });
        assert_eq!(views, HashSet::from([(1, 7), (2, 9)]));
    }
}
