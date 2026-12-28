//! Adds buttons to the toolbar over a hovered message, and text below messages.
mod hover;
mod redraws;
mod registry;
mod seen;
mod toolbar;
mod types;

use crate::{
    api::{theme, views},
    engine::{
        find::message::Messages,
        patch::{Patch, call, function, optional_function},
    },
    guard::{self, Part},
    ui,
};
pub(super) use hover::{hovered, with_buttons};
pub(super) use redraws::redraw_all;
use redraws::redraw_changed;
pub use redraws::{ViewId, changed, changed_by, current_view, next_frame, redraw};
use registry::{ACCESSORIES, LOOKS, STRIPS, read as registry_read};
pub use registry::{add_accessory, add_button, restyle, strip_components};
pub(crate) use seen::building;
pub use seen::get;
use seen::{DRAWING, ROW_OF, read_row};
pub(super) use seen::{drawing, shared_id, view};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::OnceLock,
    time::Instant,
};
use toolbar::{
    ATTACH, REACT, RECEIVE, RECORD, attach_detour, react_detour, receive_detour, record_detour,
};
pub(super) use toolbar::{command_of, commands};
pub use types::{
    Accessories, Accessory, Button, Colors, Link, Look, Message, Place, Press, Restyle, Strip,
};

type RowFn = unsafe extern "C" fn(
    *mut c_void,
    *const u8,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    f32,
) -> *mut c_void;

static FOUND: OnceLock<Messages> = OnceLock::new();

static ROW: OnceLock<RowFn> = OnceLock::new();

/// What tells our button apart goes in before what adds it.
pub(crate) static PATCH: Patch<Messages> = Patch {
    name: "Messages",
    shared: true,
    required: true,
    find: |discord| discord.messages().cloned(),
    replacement: &[
        function(
            |found| found.toolbar.receive[0],
            &RECEIVE[0],
            receive_detour::<0>,
        ),
        function(
            |found| found.toolbar.receive[1],
            &RECEIVE[1],
            receive_detour::<1>,
        ),
        optional_function(
            |found| found.toolbar.extra_receive,
            &RECEIVE[2],
            receive_detour::<2>,
        ),
        call(|found| found.toolbar.attach, &ATTACH, attach_detour),
        call(|found| found.toolbar.record, &RECORD, record_detour),
        function(|found| found.row, &ROW, row_detour),
        call(|found| found.toolbar.react, &REACT, react_detour),
    ],
    ready: |found| {
        let _ = FOUND.set(found);
        Ok(())
    },
    ..Patch::BASE
};

/// Restores a temporarily zeroed component vector length even if anything unwinds.
struct RestoreLength(*mut usize, usize);

impl Drop for RestoreLength {
    fn drop(&mut self) {
        unsafe { self.0.write(self.1) };
    }
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn row_detour(
    out: *mut c_void,
    row: *const u8,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    window: usize,
    a9: usize,
    a10: usize,
    f0: f32,
) -> *mut c_void {
    if !guard::allowed(Part::Rows) {
        return unsafe { ROW.wait()(out, row, a2, a3, a4, a5, a6, a7, window, a9, a10, f0) };
    }
    let pre_start = Instant::now();
    let read = match catch_unwind(|| unsafe { read_row(row, window as *const u8) }) {
        Ok(read) => read,
        Err(_) => {
            guard::panicked(Part::Rows, "read_row");
            None
        }
    };
    if catch_unwind(|| unsafe { redraw_changed(window as *mut c_void, a9 as *mut c_void) }).is_err()
    {
        guard::panicked(Part::Rows, "redraw_changed");
    }
    // The row draws no components while their vector is empty. Nothing is
    // dropped, and the length goes back right after.
    let saved = match catch_unwind(AssertUnwindSafe(|| {
        read.as_ref().and_then(|(message, length)| {
            registry_read(&STRIPS)
                .iter()
                .any(|strip| strip(message))
                .then(|| RestoreLength(*length, unsafe { length.replace(0) }))
        })
    })) {
        Ok(saved) => saved,
        Err(_) => {
            guard::panicked(Part::Rows, "strip_components");
            None
        }
    };
    let outer = ROW_OF.replace(read.as_ref().map(|(message, _)| message.id));
    let (tint, background) = match catch_unwind(AssertUnwindSafe(|| {
        let (mut tint, mut background) = (None, None);
        if let Some((message, _)) = &read {
            for look in registry_read(&LOOKS).iter() {
                let colors = look(message);
                if tint.is_none() {
                    tint = colors.tint;
                }
                if background.is_none() {
                    background = colors.background;
                }
            }
        }
        (tint, background)
    })) {
        Ok(colors) => colors,
        Err(_) => {
            guard::panicked(Part::Rows, "restyle");
            (None, None)
        }
    };
    if saved.is_some() || tint.is_some() || background.is_some() {
        guard::acting(Part::Rows);
    }
    let outer_drawn = DRAWING.replace(read.as_ref().map(|(message, _)| message.clone()));
    let id = read.as_ref().map(|(message, _)| message.id);
    let pre_elapsed = pre_start.elapsed();
    let (result, moved) = hover::watch(id, || {
        theme::with(tint, || unsafe {
            ROW.wait()(out, row, a2, a3, a4, a5, a6, a7, window, a9, a10, f0)
        })
    });
    let post_start = Instant::now();
    // Its images may have been drawn before that was known.
    if moved
        && id.is_some_and(views::grayed)
        && catch_unwind(|| unsafe { next_frame(window as *mut c_void, a9 as *mut c_void) }).is_err()
    {
        guard::panicked(Part::Rows, "next_frame");
    }
    ROW_OF.set(outer);
    DRAWING.set(outer_drawn);
    drop(saved);
    if let Some((message, _)) = read
        && catch_unwind(AssertUnwindSafe(|| {
            for accessory in registry_read(&ACCESSORIES)
                .iter()
                .filter_map(|accessory| accessory(&message))
            {
                guard::acting(Part::Rows);
                unsafe { ui::accessory(out, message.id, &accessory) };
                if accessory.changing {
                    unsafe { next_frame(window as *mut c_void, a9 as *mut c_void) };
                }
            }
            if let Some(color) = background {
                guard::acting(Part::Rows);
                unsafe { ui::behind(out, color) };
            }
        }))
        .is_err()
    {
        guard::panicked(Part::Rows, "accessories");
    }
    guard::record_ui(Part::Rows, pre_elapsed + post_start.elapsed());
    result
}
