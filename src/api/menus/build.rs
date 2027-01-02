//! Builds native Mana `MenuItem` entries and dispatches menu clicks.
use super::{Item, PATCHES, Target};
use crate::{
    api::{App, mana_icon},
    engine::{
        find::{
            menus::{ACTION, CLICK, Items as Makers, PROPS, SEPARATOR},
            ui::SCRATCH,
        },
        patch::fn_at,
    },
    guard,
    ui::{Handler, SharedString},
};
use std::{
    ffi::c_void,
    sync::{Mutex, PoisonError},
};

/// A `Vec<MenuItem>`.
#[repr(C)]
pub(super) struct Items {
    cap: usize,
    ptr: *mut u8,
    len: usize,
}

#[repr(C, align(16))]
struct Scratch([u8; SCRATCH]);

/// Items whose clicks are kept, a few menus' worth. Older ones are reused.
const CLICKS: usize = 256;

static CLICKED: Mutex<Vec<(&'static Handler, Target, Item)>> = Mutex::new(Vec::new());
static NEXT: Mutex<usize> = Mutex::new(0);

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

/// Appends a separator and every patch's items.
pub(super) unsafe fn add(makers: &Makers, items: *mut Items, target: Target) {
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
            fn_at::<unsafe extern "C" fn(*mut Items)>(makers.grow)(items);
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
        fn_at::<unsafe extern "C" fn(*mut u8, *const SharedString, u8, u8) -> *mut u8>(
            makers.props,
        )(
            built.0.as_mut_ptr().add(PROPS),
            &SharedString::new(item.label),
            0,
            0,
        );
        let mut named = Scratch::new();
        fn_at::<unsafe extern "C" fn(*mut Scratch, *mut Scratch, *const u8, usize) -> *mut Scratch>(
            makers.with_id,
        )(&mut named, &mut built, item.id.as_ptr(), item.id.len());
        if let Some(icon) = item.icon.and_then(mana_icon) {
            let mut before = std::mem::replace(&mut named, Scratch::new());
            fn_at::<With<u16>>(makers.with_icon)(&mut named, &mut before, icon);
        }
        if item.danger {
            /// Discord's number for the color of what cannot be undone.
            const DANGER: u8 = 2;
            let mut before = std::mem::replace(&mut named, Scratch::new());
            fn_at::<With<u8>>(makers.with_color)(&mut named, &mut before, DANGER);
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
