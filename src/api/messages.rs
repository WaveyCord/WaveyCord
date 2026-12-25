//! Adds buttons to the toolbar over a hovered message, and text below messages.
//! Bindings adapted from Sunbird (EUPL-1.2); see THIRD_PARTY.md.
use super::{
    App,
    theme::{self, Tint},
};
use crate::engine::{
    find::message::{COMMAND_MESSAGE, COUNTED, Messages},
    hook,
};
use crate::{
    guard,
    ui::{self, SharedString},
};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    ffi::c_void,
    rc::Rc,
    sync::{Mutex, OnceLock, PoisonError, RwLock},
};

type Node = *mut c_void;
/// The toolbar's context, whose `message` field holds the address of an id.
type Context = *const *const *const u8;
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
type SerializeFn = unsafe extern "C" fn(*const u8, *mut *mut RawVec) -> *mut c_void;
type NotifyFn = unsafe extern "C" fn(*mut c_void, u32, u32);
type ReactFn = unsafe extern "C" fn(Node, usize, Context) -> Node;
type ButtonFn = unsafe extern "C" fn(
    *const *const u8,
    *const u8,
    usize,
    u16,
    *mut SharedString,
    u8,
    u8,
    u8,
) -> Node;
type AttachFn = unsafe extern "C" fn(*mut u8, *const u8, *mut u8) -> *mut u8;
type RecordFn = unsafe extern "C" fn(Node, u64, u8) -> Node;
type ReceiveFn = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const Click);
type ChildFn = unsafe extern "C" fn(Node, Node) -> Node;
/// The data and vtable of an `Rc<dyn Any>`.
type Click = (*const u8, *const usize);

/// Discord's own `Vec`, as this build lays it out.
#[repr(C)]
struct RawVec {
    cap: usize,
    ptr: *mut u8,
    len: usize,
}

/// Discord's number for Reply, a button with no popout of its own.
const REPLY: u8 = 1;
/// Marks a press where other commands have a message's id, clear in ids until 2084.
const OURS: u64 = 1 << 63;
const MAX_SEEN: usize = 512;
/// Button presses kept, far more than one toolbar's.
const MAX_PRESSES: usize = 4096;

/// Messages to draw again, which only the render thread can do.
static CHANGED: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// The users whose messages need to be drawn again.
static CHANGED_BY: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// A message, as Discord's own serializer writes it.
pub struct Message {
    pub id: u64,
    pub json: serde_json::Value,
}

/// How a button looks on one message.
pub struct Look {
    /// The name of a Mana icon, like `Eye`.
    pub icon: &'static str,
    pub label: &'static str,
}

/// A button in the toolbar over a hovered message.
#[derive(Clone, Copy)]
pub struct Button {
    /// Unique among buttons.
    pub id: &'static str,
    /// How it looks, or `None` on messages without it.
    pub look: fn(&Message) -> Option<Look>,
    pub click: fn(&Message, &App),
}

/// Lines of muted text below a message.
pub struct Accessory {
    /// Kept with [`ui::keep`] where it is made up.
    pub text: &'static str,
    /// The name of a Mana icon before the text.
    pub icon: Option<&'static str>,
    pub place: Place,
    pub italic: bool,
    /// A line of its own below it.
    pub link: Option<Link>,
    /// Whether it is about to change, so the message draws again and again.
    pub changing: bool,
}

/// A line with a link in it, in Discord's own look.
pub struct Link {
    /// What is before the link and after it.
    pub around: [&'static str; 2],
    pub label: &'static str,
    pub press: Press,
}

/// Runs with the message's id.
pub type Press = fn(u64, &App);

/// Where a line of an [`Accessory`] goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Right below the message.
    Below,
    /// Half a line below the message.
    Apart,
    /// On the message's last line, which is empty: Discord keeps a message that
    /// shows nothing one line tall.
    Within,
}

/// Gives the text below a message, if any.
pub type Accessories = fn(&Message) -> Option<Accessory>;
/// Whether a message goes without its components.
pub type Strip = fn(&Message) -> bool;

/// How a message looks other than usual.
#[derive(Clone, Copy, Default)]
pub struct Colors {
    /// Colors of the theme to draw it with.
    pub tint: Option<Tint>,
    /// What to lay behind it, as `0xRRGGBBAA`.
    pub background: Option<u32>,
}
pub type Restyle = fn(&Message) -> Colors;

static LOOKS: RwLock<Vec<Restyle>> = RwLock::new(Vec::new());
static BUTTONS: RwLock<Vec<Button>> = RwLock::new(Vec::new());
static ACCESSORIES: RwLock<Vec<Accessories>> = RwLock::new(Vec::new());
static STRIPS: RwLock<Vec<Strip>> = RwLock::new(Vec::new());

fn list<T: Copy>(from: &RwLock<Vec<T>>) -> Vec<T> {
    from.read().unwrap_or_else(PoisonError::into_inner).clone()
}

fn add<T>(to: &RwLock<Vec<T>>, new: T) {
    to.write().unwrap_or_else(PoisonError::into_inner).push(new);
}

pub fn add_button(button: Button) {
    add(&BUTTONS, button);
}

pub fn add_accessory(accessory: Accessories) {
    add(&ACCESSORIES, accessory);
}

/// Has the messages that `look` picks drawn in other colors.
pub fn restyle(look: Restyle) {
    add(&LOOKS, look);
}

pub fn strip_components(strip: Strip) {
    add(&STRIPS, strip);
}

/// The message `id`, if a row lately drew it.
pub fn get(id: u64) -> Option<Rc<Message>> {
    SEEN.with_borrow(|seen| seen.get(&id)?.message.clone())
}

/// The id of a message that an element holds as an `Arc`.
///
/// # Safety
/// `shared` is null or such an `Arc`.
pub(super) unsafe fn shared_id(shared: *const c_void) -> Option<u64> {
    let found = FOUND.get().filter(|_| !shared.is_null())?;
    Some(unsafe { shared.byte_add(COUNTED + found.id).cast::<u64>().read() })
}

/// The view that lately drew the message `id`.
pub(super) fn view(id: u64) -> Option<ViewId> {
    SEEN.with_borrow(|seen| seen.get(&id)?.view)
}

/// The message whose row is being built, with all of it.
pub(super) fn drawing() -> Option<Rc<Message>> {
    DRAWING.with_borrow(Clone::clone)
}

/// The message whose row is being built.
pub(super) fn building() -> Option<u64> {
    ROW_OF.get()
}

static FOUND: OnceLock<Messages> = OnceLock::new();
static ROW: OnceLock<RowFn> = OnceLock::new();
static REACT: OnceLock<ReactFn> = OnceLock::new();
static ATTACH: OnceLock<AttachFn> = OnceLock::new();
static RECORD: OnceLock<RecordFn> = OnceLock::new();
static RECEIVE: [OnceLock<ReceiveFn>; 2] = [const { OnceLock::new() }; 2];
/// The tags of the command a toolbar button sends, read off our first one.
static COMMAND: OnceLock<[u64; 2]> = OnceLock::new();

/// A GPUI view's `(generation, index)`.
pub type ViewId = (u32, u32);

/// A message as last read, and the version of it that was read.
struct Seen {
    version: (usize, [usize; 4]),
    message: Option<Rc<Message>>,
    /// The view that drew it.
    view: Option<ViewId>,
}

thread_local! {
    static SEEN: RefCell<HashMap<u64, Seen>> = RefCell::default();
    /// The message whose row is being built.
    static ROW_OF: Cell<Option<u64>> = const { Cell::new(None) };
    static DRAWING: RefCell<Option<Rc<Message>>> = const { RefCell::new(None) };
    /// The press of the button being built.
    static BUILDING: Cell<Option<u64>> = const { Cell::new(None) };
    /// What each press stands for: a message and a button's id.
    static PRESSES: RefCell<Vec<(u64, &'static str)>> = const { RefCell::new(Vec::new()) };
    /// Discord's allocator grows this and it is reused, never freed.
    static JSON: RefCell<RawVec> = const {
        RefCell::new(RawVec { cap: 0, ptr: std::ptr::dangling_mut(), len: 0 })
    };
}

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

/// The message `row` is about to draw, and the length of its components.
unsafe fn read_row(row: *const u8, window: *const u8) -> Option<(Rc<Message>, *mut usize)> {
    let found = FOUND.get()?;
    let shared = unsafe { row.add(found.shared).cast::<*mut u8>().read_unaligned() };
    if shared.is_null() {
        return None;
    }
    let message = unsafe { shared.add(COUNTED) };
    let id = unsafe { message.add(found.id).cast::<u64>().read() };
    // An edit or a late embed usually moves the message, and changes these.
    let lengths = found
        .media
        .map(|field| unsafe { &raw mut (*message.add(field).cast::<RawVec>()).len });
    let counts = lengths.map(|length| unsafe { length.read() });
    let version = (message.addr(), counts);
    SEEN.with_borrow_mut(|seen| {
        if seen.len() >= MAX_SEEN && !seen.contains_key(&id) {
            seen.clear();
        }
        let entry = seen.entry(id).or_insert_with(|| Seen {
            version: (0, [0; 4]),
            message: None,
            view: None,
        });
        entry.view = unsafe { current_view(window) };
        if entry.version != version {
            entry.message = unsafe { json(found, message) }
                .and_then(|json| serde_json::from_slice::<serde_json::Value>(&json).ok())
                .filter(|json| json["id"].as_str() == Some(id.to_string().as_str()))
                .map(|json| Rc::new(Message { id, json }));
            entry.version = version;
        }
        Some((entry.message.clone()?, lengths[3]))
    })
}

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

/// The message as Discord's own serializer writes it.
unsafe fn json(found: &Messages, message: *const u8) -> Option<Vec<u8>> {
    JSON.with_borrow_mut(|buffer| {
        buffer.len = 0;
        let mut serializer = &raw mut *buffer;
        // SAFETY: `message` is live, and the serializer is a `&mut Vec<u8>`
        // that only Discord's allocator has grown.
        unsafe {
            let error = std::mem::transmute::<usize, SerializeFn>(found.serialize)(
                message,
                &raw mut serializer,
            );
            (error.is_null() && buffer.len <= buffer.cap)
                .then(|| std::slice::from_raw_parts(buffer.ptr, buffer.len).to_vec())
        }
    })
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
unsafe fn redraw_changed(window: *mut c_void, app: *mut c_void) {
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
pub(super) unsafe fn redraw_all(app: *mut c_void) {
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

/// Adds the plugins' buttons ahead of React.
unsafe extern "C" fn react_detour(node: Node, shown: usize, cx: Context) -> Node {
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
        Some((button, super::icon(look.icon)?, look.label))
    });
    let buttons = buttons.filter(|_| guard::allowed(guard::Part::Toolbar));
    for (button, icon, label) in buttons {
        guard::acting(guard::Part::Toolbar);
        let mut label = SharedString::new(label);
        BUILDING.set(Some(press(id, button.id)));
        // SAFETY: Discord's own builder with its buttons' argument shapes,
        // which takes `label`, then `child_node` with two live nodes.
        unsafe {
            let button = std::mem::transmute::<usize, ButtonFn>(found.toolbar.button)(
                *cx,
                button.id.as_ptr(),
                button.id.len(),
                icon,
                &raw mut label,
                REPLY,
                0,
                1,
            );
            row = std::mem::transmute::<usize, ChildFn>(found.child)(row, button);
        }
        BUILDING.set(None);
    }
    unsafe { REACT.wait()(row, shown, cx) }
}

/// A number for a press of `button` on `message`.
fn press(message: u64, button: &'static str) -> u64 {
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

/// Runs the click of the button that `press` stands for.
unsafe fn click(press: u64, app: *mut c_void) {
    let press = PRESSES.with_borrow(|presses| presses.get(usize::try_from(press).ok()?).copied());
    let Some((message, button)) = press.and_then(|(message, id)| {
        let button = list(&BUTTONS).into_iter().find(|button| button.id == id)?;
        Some((get(message)?, button))
    }) else {
        return;
    };
    (button.click)(&message, &unsafe { App::new(app) });
}

/// Puts the press in the command our button sends.
unsafe extern "C" fn attach_detour(out: *mut u8, button: *const u8, command: *mut u8) -> *mut u8 {
    unsafe {
        if let Some(press) = BUILDING.get() {
            COMMAND.get_or_init(|| command.cast::<[u64; 2]>().read_unaligned());
            command
                .add(COMMAND_MESSAGE)
                .cast::<u64>()
                .write_unaligned(OURS | press);
        }
        ATTACH.wait()(out, button, command)
    }
}

/// Keeps our button from being recorded as Reply.
unsafe extern "C" fn record_detour(node: Node, message: u64, kind: u8) -> Node {
    if BUILDING.get().is_some() {
        return node;
    }
    unsafe { RECORD.wait()(node, message, kind) }
}

/// Takes our button's presses out of the message list's clicks.
unsafe extern "C" fn receive_detour<const SLOT: usize>(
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
unsafe fn pressed((rc, vtable): Click) -> Option<u64> {
    let tags = COMMAND.get()?;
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
    (found == *tags && id & OURS != 0).then_some(id & !OURS)
}
