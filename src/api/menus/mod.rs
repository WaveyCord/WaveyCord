//! Adds items to Discord's own context menus, below its own.
mod build;

use super::App;
use crate::engine::{
    find::{
        menus::{self, Menus},
        ui::SCRATCH,
    },
    patch::{self, function},
};
use build::{Items, add};
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{OnceLock, PoisonError, RwLock},
};

/// A context menu items can go in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    /// On a message, by right click or its `...` button.
    Message,
    Channel,
    GroupDm,
    /// A DM with one person.
    Dm,
}

/// What a menu was opened on.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub menu: Menu,
    /// The id of the message or channel.
    pub id: u64,
}

/// One of Discord's menu items, below its own.
#[derive(Clone, Copy)]
pub struct Item {
    /// Unique in the menu.
    pub id: &'static str,
    pub label: &'static str,
    /// The name of a Mana icon, like `Eye`.
    pub icon: Option<&'static str>,
    /// Red, for what cannot be undone.
    pub danger: bool,
    pub click: fn(Target, &App),
}

/// Gives the items for a menu opened on `target`, if any.
pub type Patch = fn(target: Target) -> Vec<Item>;

/// `build(out, input, ..)`, `rows(out, &mut items, ..)`. None takes more,
/// and the last is a float some of them read.
type BuildFn = unsafe extern "C" fn(
    *mut c_void,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    usize,
    f32,
) -> *mut c_void;

static MENUS: OnceLock<Menus> = OnceLock::new();
static MESSAGE: OnceLock<BuildFn> = OnceLock::new();
static DM: OnceLock<BuildFn> = OnceLock::new();
static TARGETS: [OnceLock<BuildFn>; 2] = [const { OnceLock::new() }; 2];
static ROWS: OnceLock<BuildFn> = OnceLock::new();
pub(super) static PATCHES: RwLock<Vec<(Menu, Patch)>> = RwLock::new(Vec::new());

thread_local! {
    /// The menu being built, until its items are read.
    static BUILDING: Cell<Option<Target>> = const { Cell::new(None) };
}

/// Has `patch` give items each time `menu` opens.
pub fn patch(menu: Menu, patch: Patch) {
    PATCHES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push((menu, patch));
}

pub(crate) static PATCH: patch::Patch<Menus> = patch::Patch {
    name: "Context menus",
    find: |discord| {
        let found = menus::find(discord.index)?;
        if found.items.size > SCRATCH {
            return Err("menu items grew".into());
        }
        Ok(found)
    },
    replacement: &[
        function(|found| found.message, &MESSAGE, message_detour),
        function(|found| found.rows, &ROWS, rows_detour),
        function(|found| found.dm, &DM, dm_detour),
        function(|found| found.targets[0], &TARGETS[0], target_detour::<0>),
        function(|found| found.targets[1], &TARGETS[1], target_detour::<1>),
    ],
    ready: |found| {
        let _ = MENUS.set(found);
        Ok(())
    },
    ..patch::Patch::BASE
};

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn message_detour(
    out: *mut c_void,
    input: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    scale: f32,
) -> *mut c_void {
    let menus = MENUS.wait();
    // The builder consumes its input, so the id is read first.
    let id = unsafe {
        (input as *const u8)
            .add(menus.message_id)
            .cast::<u64>()
            .read_unaligned()
    };
    let result = unsafe { MESSAGE.wait()(out, input, a2, a3, a4, a5, a6, a7, scale) };
    let target = Target {
        menu: Menu::Message,
        id,
    };
    let _ = std::panic::catch_unwind(|| unsafe { add(&menus.items, out.cast(), target) });
    result
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn dm_detour(
    out: *mut c_void,
    id: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    scale: f32,
) -> *mut c_void {
    let result = unsafe { DM.wait()(out, id, a2, a3, a4, a5, a6, a7, scale) };
    let target = Target {
        menu: Menu::Dm,
        id: id as u64,
    };
    let makers = &MENUS.wait().items;
    let _ = std::panic::catch_unwind(|| unsafe { add(makers, out.cast(), target) });
    result
}

#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn target_detour<const SLOT: usize>(
    out: *mut c_void,
    id: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    scale: f32,
) -> *mut c_void {
    let before = BUILDING.replace(Some(Target {
        menu: [Menu::Channel, Menu::GroupDm][SLOT],
        id: id as u64,
    }));
    let result = unsafe { TARGETS[SLOT].wait()(out, id, a2, a3, a4, a5, a6, a7, scale) };
    BUILDING.set(before);
    result
}

/// Adds to the items a builder has just finished, before they are read.
#[allow(clippy::too_many_arguments)]
unsafe extern "C" fn rows_detour(
    out: *mut c_void,
    items: usize,
    a2: usize,
    a3: usize,
    a4: usize,
    a5: usize,
    a6: usize,
    a7: usize,
    scale: f32,
) -> *mut c_void {
    if let Some(target) = BUILDING.take() {
        let makers = &MENUS.wait().items;
        let _ = std::panic::catch_unwind(|| unsafe { add(makers, items as *mut Items, target) });
    }
    unsafe { ROWS.wait()(out, items, a2, a3, a4, a5, a6, a7, scale) }
}
