//! Has the tools over the list of requests be small, so that more of it shows.
use super::{DRAWING, noise};
use crate::{
    api::modal,
    engine::patch::{Patch, byte, call},
    plugins::dev_tools::{
        find::{MIDDLE, Sizes, sizes},
        patch::enabled,
    },
    ui::{self, Button, Div},
};
use std::sync::OnceLock;

type AddFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut Button) -> *mut Div;
type ListFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut Div) -> *mut Div;
type FieldFn = unsafe extern "C" fn(*mut Div, *mut Div, *mut u8) -> *mut Div;

const SMALL: u8 = 0;

static BUTTONS: [OnceLock<AddFn>; 4] = [const { OnceLock::new() }; 4];
static PAUSE: OnceLock<AddFn> = OnceLock::new();
static FIELD: OnceLock<FieldFn> = OnceLock::new();
static LISTS: [OnceLock<ListFn>; 3] = [const { OnceLock::new() }; 3];
static FIELD_SIZE: OnceLock<usize> = OnceLock::new();

/// The page only opens for those who have the plugin, so what is in the code itself can be
/// another way for all.
pub(crate) static PATCH: Patch<Sizes> = Patch {
    name: "The size of the tools for requests",
    find: |discord| sizes(discord.index),
    replacement: &[
        byte(|found| found.bytes[0], |_| [MIDDLE, SMALL]),
        byte(|found| found.bytes[1], |_| [MIDDLE, SMALL]),
        call(|found| found.buttons[0], &BUTTONS[0], button_detour::<0>),
        call(|found| found.buttons[1], &BUTTONS[1], button_detour::<1>),
        call(|found| found.buttons[2], &BUTTONS[2], button_detour::<2>),
        call(|found| found.buttons[3], &BUTTONS[3], button_detour::<3>),
        call(|found| found.pause, &PAUSE, pause_detour),
        call(|found| found.field, &FIELD, field_detour),
        call(|found| found.lists[0], &LISTS[0], list_detour::<0>),
        call(|found| found.lists[1], &LISTS[1], list_detour::<1>),
        call(|found| found.lists[2], &LISTS[2], list_detour::<2>),
    ],
    ready: |found| {
        let _ = FIELD_SIZE.set(found.field_size);
        modal::small_fields(modal::Small {
            new: found.field_new,
            size: found.field_size,
            named: found.field_named,
        });
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn button_detour<const AT: usize>(
    out: *mut Div,
    tools: *mut Div,
    button: *mut Button,
) -> *mut Div {
    if enabled() {
        // SAFETY: Discord's own, which is given away.
        unsafe { ui::shrink(button) };
    }
    unsafe { BUTTONS[AT].wait()(out, tools, button) }
}

unsafe extern "C" fn pause_detour(out: *mut Div, tools: *mut Div, button: *mut Button) -> *mut Div {
    /// What it starts with if there is none.
    const NONE: u64 = u64::MAX - 1;
    if enabled() && unsafe { button.cast::<u64>().read_unaligned() } != NONE {
        unsafe { ui::shrink(button) };
    }
    unsafe { PAUSE.wait()(out, tools, button) }
}

unsafe extern "C" fn field_detour(out: *mut Div, row: *mut Div, field: *mut u8) -> *mut Div {
    if let Some(&size) = FIELD_SIZE.get()
        && enabled()
    {
        // SAFETY: Discord's own field, which has its size there.
        unsafe { field.add(size).write(SMALL) };
    }
    unsafe { FIELD.wait()(out, row, field) }
}

/// The search and the statuses are what is there to filter by at a glance.
unsafe extern "C" fn list_detour<const AT: usize>(
    out: *mut Div,
    row: *mut Div,
    list: *mut Div,
) -> *mut Div {
    if enabled() {
        // SAFETY: Discord's own, which is given away.
        unsafe { ui::restyle(list, |pen| pen.gone()) };
    }
    let ours = DRAWING.get().filter(|_| AT == 0);
    // SAFETY: what the page is being drawn with.
    let ours = ours.and_then(|[_, window, context]| unsafe { noise::button(window, context) });
    if let Some(ours) = ours {
        let mut longer = Div::room();
        // SAFETY: both are given away, and what they become goes on.
        return unsafe {
            ui::add(&raw mut longer, row, ours);
            LISTS[AT].wait()(out, &raw mut longer, list)
        };
    }
    unsafe { LISTS[AT].wait()(out, row, list) }
}
