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
        patch::{Patch, call, function},
    },
    ui,
};
pub(super) use hover::{hovered, with_buttons};
pub(super) use redraws::redraw_all;
use redraws::redraw_changed;
pub use redraws::{ViewId, changed, changed_by, current_view, next_frame, redraw};
use registry::{ACCESSORIES, LOOKS, STRIPS, list};
pub use registry::{add_accessory, add_button, restyle, strip_components};
pub(crate) use seen::building;
pub use seen::get;
use seen::{DRAWING, ROW_OF, read_row};
pub(super) use seen::{drawing, shared_id, view};
use std::{ffi::c_void, sync::OnceLock};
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
    let read = std::panic::catch_unwind(|| unsafe { read_row(row, window as *const u8) });
    let read = read.ok().flatten();
    unsafe { redraw_changed(window as *mut c_void, a9 as *mut c_void) };
    // The row draws no components while their vector is empty. Nothing is
    // dropped, and the length goes back right after.
    let saved = read
        .iter()
        .filter(|(message, _)| list(&STRIPS).iter().any(|strip| strip(message)))
        .map(|(_, length)| *length)
        .map(|length| (length, unsafe { length.replace(0) }))
        .collect::<Vec<_>>();
    let outer = ROW_OF.replace(read.as_ref().map(|(message, _)| message.id));
    let looks = read.iter().flat_map(|(message, _)| {
        let looks = list(&LOOKS).into_iter();
        looks.map(|look| look(message)).collect::<Vec<_>>()
    });
    let looks = looks.collect::<Vec<_>>();
    let tint = looks.iter().find_map(|look| look.tint);
    let outer_drawn = DRAWING.replace(read.as_ref().map(|(message, _)| message.clone()));
    let id = read.as_ref().map(|(message, _)| message.id);
    let (result, moved) = hover::watch(id, || {
        theme::with(tint, || unsafe {
            ROW.wait()(out, row, a2, a3, a4, a5, a6, a7, window, a9, a10, f0)
        })
    });
    // Its images may have been drawn before that was known.
    if moved && id.is_some_and(views::grayed) {
        unsafe { next_frame(window as *mut c_void, a9 as *mut c_void) };
    }
    ROW_OF.set(outer);
    DRAWING.set(outer_drawn);
    for (length, saved) in saved {
        unsafe { length.write(saved) };
    }
    if let Some((message, _)) = read {
        for accessory in list(&ACCESSORIES)
            .iter()
            .filter_map(|accessory| accessory(&message))
        {
            unsafe { ui::accessory(out, message.id, &accessory) };
            if accessory.changing {
                unsafe { next_frame(window as *mut c_void, a9 as *mut c_void) };
            }
        }
        if let Some(color) = looks.iter().find_map(|look| look.background) {
            unsafe { ui::behind(out, color) };
        }
    }
    result
}
