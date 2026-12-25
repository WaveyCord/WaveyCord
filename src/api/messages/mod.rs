//! Adds buttons to the toolbar over a hovered message, and text below messages.
mod redraws;
mod registry;
mod seen;
mod toolbar;
mod types;

use crate::{
    api::theme,
    engine::{find::message::Messages, hook},
    ui,
};
pub(super) use redraws::redraw_all;
use redraws::redraw_changed;
pub use redraws::{ViewId, changed, changed_by, current_view, next_frame, redraw};
use registry::{ACCESSORIES, LOOKS, STRIPS, list};
pub use registry::{add_accessory, add_button, restyle, strip_components};
pub use seen::get;
use seen::{DRAWING, ROW_OF, read_row};
pub(super) use seen::{building, drawing, shared_id, view};
use std::{ffi::c_void, sync::OnceLock};
use toolbar::{
    ATTACH, AttachFn, REACT, RECEIVE, RECORD, ReactFn, ReceiveFn, RecordFn, attach_detour,
    react_detour, receive_detour, record_detour,
};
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

pub(super) fn install(found: Messages) -> Result<(), String> {
    let toolbar = &FOUND.get_or_init(|| found).toolbar;
    let found = FOUND.wait();
    // The detours telling our button apart go in before the one that adds it.
    // SAFETY: Discord's threads have not started; each detour has the ABI of
    // the located function or call it takes, and every one forwards.
    unsafe {
        let receivers = [receive_detour::<0> as ReceiveFn, receive_detour::<1>];
        for ((&site, detour), slot) in toolbar.receive.iter().zip(receivers).zip(&RECEIVE) {
            let original = hook::entry(site, detour as usize)?;
            let _ = slot.set(std::mem::transmute::<usize, ReceiveFn>(original));
        }
        let original = hook::call(toolbar.attach, attach_detour as *const () as usize)?;
        let _ = ATTACH.set(std::mem::transmute::<usize, AttachFn>(original));
        let original = hook::call(toolbar.record, record_detour as *const () as usize)?;
        let _ = RECORD.set(std::mem::transmute::<usize, RecordFn>(original));
        let original = hook::entry(found.row, row_detour as *const () as usize)?;
        let _ = ROW.set(std::mem::transmute::<usize, RowFn>(original));
        let original = hook::call(toolbar.react, react_detour as *const () as usize)?;
        let _ = REACT.set(std::mem::transmute::<usize, ReactFn>(original));
    }
    Ok(())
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
    let result = theme::with(tint, || unsafe {
        ROW.wait()(out, row, a2, a3, a4, a5, a6, a7, window, a9, a10, f0)
    });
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
