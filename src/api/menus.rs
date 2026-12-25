//! Adds items to Discord's own context menus, below its own.
use super::App;
use crate::{
    engine::{
        find::{
            menus::{ACTION, CLICK, Items as Makers, Menus, PROPS, SEPARATOR},
            ui::SCRATCH,
        },
        hook,
    },
    guard,
    ui::{Handler, SharedString},
};
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{Mutex, OnceLock, PoisonError, RwLock},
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

/// A `Vec<MenuItem>`.
#[repr(C)]
struct Items {
    cap: usize,
    ptr: *mut u8,
    len: usize,
}

#[repr(C, align(16))]
struct Scratch([u8; SCRATCH]);

/// Items whose clicks are kept, a few menus' worth. Older ones are reused.
const CLICKS: usize = 256;

static MENUS: OnceLock<Menus> = OnceLock::new();
static MESSAGE: OnceLock<BuildFn> = OnceLock::new();
static DM: OnceLock<BuildFn> = OnceLock::new();
static TARGETS: [OnceLock<BuildFn>; 2] = [const { OnceLock::new() }; 2];
static ROWS: OnceLock<BuildFn> = OnceLock::new();
static PATCHES: RwLock<Vec<(Menu, Patch)>> = RwLock::new(Vec::new());
static CLICKED: Mutex<Vec<(&'static Handler, Target, Item)>> = Mutex::new(Vec::new());
static NEXT: Mutex<usize> = Mutex::new(0);

thread_local! {
    /// The menu being built, until its items are read.
    static BUILDING: Cell<Option<Target>> = const { Cell::new(None) };
}

impl Scratch {
    const fn new() -> Self {
        Self([0; SCRATCH])
    }

    fn put<T>(&mut self, at: usize, value: T) {
        assert!(at + size_of::<T>() <= self.0.len());
        unsafe {
            self.0
                .as_mut_ptr()
                .add(at)
                .cast::<T>()
                .write_unaligned(value)
        };
    }
}

/// Has `patch` give items each time `menu` opens.
pub fn patch(menu: Menu, patch: Patch) {
    PATCHES
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push((menu, patch));
}

pub fn install(found: Menus) -> Result<(), String> {
    if found.items.size > SCRATCH {
        return Err("menu items grew".into());
    }
    let _ = MENUS.set(found);
    let hook = |target, detour: BuildFn| {
        // SAFETY: Discord's threads have not started, and the detours take and
        // forward more arguments than any of these functions has.
        unsafe {
            hook::entry(target, detour as usize)
                .map(|original| std::mem::transmute::<usize, BuildFn>(original))
        }
    };
    let _ = MESSAGE.set(hook(found.message, message_detour)?);
    let _ = ROWS.set(hook(found.rows, rows_detour)?);
    let _ = DM.set(hook(found.dm, dm_detour)?);
    let detours = [target_detour::<0> as BuildFn, target_detour::<1>];
    for ((target, detour), slot) in found.targets.into_iter().zip(detours).zip(&TARGETS) {
        let _ = slot.set(hook(target, detour)?);
    }
    Ok(())
}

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

/// Appends a separator and every patch's items.
unsafe fn add(makers: &Makers, items: *mut Items, target: Target) {
    let added = PATCHES
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .filter(|(menu, _)| *menu == target.menu)
        .flat_map(|(_, patch)| patch(target))
        .collect::<Vec<_>>();
    if items.is_null() || added.is_empty() || !guard::allowed(guard::Part::Menus) {
        return;
    }
    guard::acting(guard::Part::Menus);
    let mut separator = Scratch::new();
    separator.put(0, SEPARATOR);
    unsafe {
        push(makers, items, &mut separator);
        for item in added {
            push(makers, items, &mut native(makers, target, item));
        }
    }
}

unsafe fn push(makers: &Makers, items: *mut Items, item: &mut Scratch) {
    // SAFETY: Discord's `Vec` and the item its own builders filled, which it
    // takes over.
    unsafe {
        if (*items).len == (*items).cap {
            std::mem::transmute::<usize, unsafe extern "C" fn(*mut Items)>(makers.grow)(items);
        }
        let end = (*items).ptr.add((*items).len * makers.size);
        end.copy_from_nonoverlapping(item.0.as_ptr(), makers.size);
        (*items).len += 1;
    }
}

/// `item` as Discord's `MenuItem::Action`.
unsafe fn native(makers: &Makers, target: Target, item: Item) -> Scratch {
    type With<T> = unsafe extern "C" fn(*mut Scratch, *mut Scratch, T) -> *mut Scratch;
    let mut built = Scratch::new();
    built.put(0, [ACTION, 0]);
    built.put(CLICK, handler(target, item).boxed());
    // SAFETY: Discord's own builders, each moving the item to a new buffer that
    // is larger than it.
    unsafe {
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut u8, *const SharedString, u8, u8) -> *mut u8,
        >(makers.props)(
            built.0.as_mut_ptr().add(PROPS),
            &SharedString::new(item.label),
            0,
            0,
        );
        let mut named = Scratch::new();
        std::mem::transmute::<
            usize,
            unsafe extern "C" fn(*mut Scratch, *mut Scratch, *const u8, usize) -> *mut Scratch,
        >(makers.with_id)(&mut named, &mut built, item.id.as_ptr(), item.id.len());
        if let Some(icon) = item.icon.and_then(super::mana_icon) {
            let mut before = std::mem::replace(&mut named, Scratch::new());
            std::mem::transmute::<usize, With<u16>>(makers.with_icon)(
                &mut named,
                &mut before,
                icon,
            );
        }
        if item.danger {
            /// Discord's number for the color of what cannot be undone.
            const DANGER: u8 = 2;
            let mut before = std::mem::replace(&mut named, Scratch::new());
            std::mem::transmute::<usize, With<u8>>(makers.with_color)(
                &mut named,
                &mut before,
                DANGER,
            );
        }
        named
    }
}

/// A handler that runs `item`'s click, from a pool that never shrinks.
fn handler(target: Target, item: Item) -> &'static Handler {
    let mut clicks = CLICKED.lock().unwrap_or_else(PoisonError::into_inner);
    if clicks.len() < CLICKS {
        let handler = Box::leak(Box::new(Handler::with_value([clicked; 3], clicks.len())));
        clicks.push((handler, target, item));
        return handler;
    }
    let mut next = NEXT.lock().unwrap_or_else(PoisonError::into_inner);
    let click = &mut clicks[*next];
    *next = (*next + 1) % CLICKS;
    click.1 = target;
    click.2 = item;
    click.0
}

/// `call(self, event, window, context)`, whose `self` is a place in [`CLICKED`]. Unlike a
/// button's, it is given the menu's context, which starts with a reference to the app.
unsafe extern "C" fn clicked(
    data: *const c_void,
    _event: *mut c_void,
    _window: *mut c_void,
    context: *mut c_void,
) {
    let click = CLICKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(unsafe { data.cast::<usize>().read() })
        .map(|&(_, target, item)| (target, item.click));
    if let Some((target, click)) = click {
        // SAFETY: the live context of the menu, for the length of the click.
        click(target, &unsafe {
            App::new(context.cast::<*mut c_void>().read())
        });
    }
}
