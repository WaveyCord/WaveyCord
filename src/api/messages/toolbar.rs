//! The buttons over a hovered message.
use super::{
    FOUND,
    registry::{BUTTONS, list},
    seen::{BUILDING, PRESSES, get},
};
use crate::{
    api::{App, texts},
    engine::find::message::COMMAND_MESSAGE,
    guard,
    ui::SharedString,
};
use std::{ffi::c_void, sync::OnceLock};

pub(super) type Node = *mut c_void;

/// The toolbar's context, whose `message` field holds the address of an id.
pub(super) type Context = *const *const *const u8;

pub(super) type ReactFn = unsafe extern "C" fn(Node, usize, Context) -> Node;

pub(super) type ButtonFn = unsafe extern "C" fn(
    *const *const u8,
    *const u8,
    usize,
    u16,
    *mut SharedString,
    u8,
    u8,
    u8,
) -> Node;

pub(super) type AttachFn = unsafe extern "C" fn(*mut u8, *const u8, *mut u8) -> *mut u8;

pub(super) type RecordFn = unsafe extern "C" fn(Node, u64, u8) -> Node;

pub(super) type ReceiveFn =
    unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const Click);

pub(super) type ChildFn = unsafe extern "C" fn(Node, Node) -> Node;

/// The data and vtable of an `Rc<dyn Any>`.
pub(super) type Click = (*const u8, *const usize);

/// Discord's number for Reply, a button with no popout of its own.
pub(super) const REPLY: u8 = 1;

/// Marks a press where other commands have a message's id, clear in ids until 2084.
pub(super) const OURS: u64 = 1 << 63;

/// Button presses kept, far more than one toolbar's.
pub(super) const MAX_PRESSES: usize = 4096;

pub(super) static REACT: OnceLock<ReactFn> = OnceLock::new();

pub(super) static ATTACH: OnceLock<AttachFn> = OnceLock::new();

pub(super) static RECORD: OnceLock<RecordFn> = OnceLock::new();

pub(super) static RECEIVE: [OnceLock<ReceiveFn>; 3] = [const { OnceLock::new() }; 3];

/// The tags of the command a toolbar button sends and a mask for the first tag word.
pub(super) static COMMAND: OnceLock<([u64; 2], u64)> = OnceLock::new();

/// Adds the plugins' buttons ahead of React.
pub(super) unsafe extern "C" fn react_detour(node: Node, shown: usize, cx: Context) -> Node {
    let found = FOUND.wait();
    let id = unsafe {
        (*cx)
            .byte_add(found.toolbar.message)
            .read()
            .cast::<u64>()
            .read_unaligned()
    };
    let mut row = node;
    let message = get(id);
    let buttons = list(&BUTTONS).into_iter().filter_map(|button| {
        let look = (button.look)(message.as_ref()?)?;
        Some((button, crate::api::mana_icon(look.icon)?, look.label))
    });
    let buttons = buttons.filter(|_| guard::allowed(guard::Part::Toolbar));
    for (button, icon, label) in buttons {
        guard::acting(guard::Part::Toolbar);
        let mut label = SharedString::new(label);
        BUILDING.set(Some(press(id, button.id)));
        // SAFETY: Discord's own builder with its buttons' argument shapes,
        // which takes `label`, then `child_node` with two live nodes.
        unsafe {
            let button = crate::engine::patch::fn_at::<ButtonFn>(found.toolbar.button)(
                *cx,
                button.id.as_ptr(),
                button.id.len(),
                icon,
                &raw mut label,
                REPLY,
                0,
                1,
            );
            row = crate::engine::patch::fn_at::<ChildFn>(found.child)(row, button);
        }
        BUILDING.set(None);
    }
    unsafe { REACT.wait()(row, shown, cx) }
}

/// A number for a press of `button` on `message`.
pub(super) fn press(message: u64, button: &'static str) -> u64 {
    PRESSES.with_borrow_mut(|presses| {
        let press = (message, button);
        let at = presses.iter().position(|known| *known == press);
        let at = at.unwrap_or_else(|| {
            if presses.len() >= MAX_PRESSES {
                presses.clear();
            }
            presses.push(press);
            presses.len() - 1
        });
        at as u64
    })
}

/// What a command that is a press of `button` has for its message.
pub(in crate::api) fn command_of(message: u64, button: &'static str) -> u64 {
    OURS | press(message, button)
}

/// Tells how Discord's commands about one message open.
pub(in crate::api) fn commands(tags: [u64; 2], tag_mask: u64) {
    let _ = COMMAND.set((tags, tag_mask));
}

/// Runs the click of the button that `press` stands for.
pub(super) unsafe fn click(press: u64, app: *mut c_void) {
    let press = PRESSES.with_borrow(|presses| presses.get(usize::try_from(press).ok()?).copied());
    if let Some((message, texts::EDITED)) = press {
        texts::pressed(message, &unsafe { App::new(app) });
        return;
    }
    let Some((message, button)) = press.and_then(|(message, id)| {
        let button = list(&BUTTONS).into_iter().find(|button| button.id == id)?;
        Some((get(message)?, button))
    }) else {
        return;
    };
    (button.click)(&message, &unsafe { App::new(app) });
}

/// Puts the press in the command our button sends.
pub(super) unsafe extern "C" fn attach_detour(
    out: *mut u8,
    button: *const u8,
    command: *mut u8,
) -> *mut u8 {
    unsafe {
        if let Some(press) = BUILDING.get() {
            COMMAND.get_or_init(|| (command.cast::<[u64; 2]>().read_unaligned(), u64::MAX));
            command
                .add(COMMAND_MESSAGE)
                .cast::<u64>()
                .write_unaligned(OURS | press);
        }
        ATTACH.wait()(out, button, command)
    }
}

/// Keeps our button from being recorded as Reply.
pub(super) unsafe extern "C" fn record_detour(node: Node, message: u64, kind: u8) -> Node {
    if BUILDING.get().is_some() {
        return node;
    }
    unsafe { RECORD.wait()(node, message, kind) }
}

/// Takes our button's presses out of the message list's clicks.
pub(super) unsafe extern "C" fn receive_detour<const SLOT: usize>(
    window: *mut c_void,
    app: *mut c_void,
    handler: *mut c_void,
    event: *const Click,
) {
    if let Some(press) = unsafe { pressed(*event) } {
        unsafe { click(press, app) };
        return;
    }
    unsafe { RECEIVE[SLOT].wait()(window, app, handler, event) }
}

/// The press of our button, when `click` is its command.
///
/// # Safety
/// `click` is the data and vtable of a live `Rc<dyn Any>`.
pub(super) unsafe fn pressed((rc, vtable): Click) -> Option<u64> {
    let (tags, mask) = COMMAND.get()?;
    // SAFETY: a vtable opens with its drop, size and alignment; the value lies
    // past the two counts, and only what `size` covers is read.
    let (found, id) = unsafe {
        let (size, align) = (vtable.add(1).read(), vtable.add(2).read());
        if size < COMMAND_MESSAGE + size_of::<u64>() {
            return None;
        }
        let value = rc.add((2 * size_of::<usize>()).next_multiple_of(align));
        (
            value.cast::<[u64; 2]>().read_unaligned(),
            value.add(COMMAND_MESSAGE).cast::<u64>().read_unaligned(),
        )
    };
    let matches = (found[0] & mask) == (tags[0] & mask) && found[1] == tags[1];
    (matches && id & OURS != 0).then_some(id & !OURS)
}
