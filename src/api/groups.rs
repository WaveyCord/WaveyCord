//! Has Discord collapse messages into one line, as it does those of people who are
//! blocked. It groups neighbours of one kind, counts them, and shows them on a click.
//!
//! The kind here is one of our own. Discord only ever looks whether two are the same, but
//! for the icon and the text of the line, which are given here.
use crate::{
    engine::{
        find::groups::{self, BLOCKED, Groups},
        patch::{Patch, function},
    },
    guard,
};
use std::{
    cell::Cell,
    ffi::c_void,
    sync::{Once, OnceLock},
};

/// Past Discord's own kinds.
const OURS: u8 = 5;
/// The kind of those who are blocked, whose icon the line has.
const OF_BLOCKED: u32 = 1;
const NAME: &str = "WAVEYCORD_DELETED_MESSAGE_COUNT";
const TEXT: &str = "{count, plural, =0 {No deleted messages} one {# deleted message} \
                    other {# deleted messages}}";

/// `fill(out, client, &message, ..) -> out`.
type FillFn = unsafe extern "C" fn(
    *mut u8,
    *const c_void,
    *const u8,
    *const c_void,
    *const c_void,
    *const c_void,
) -> *mut u8;
/// `said(out, kind, count, ..) -> out`, which opens with a name and a text.
type SaidFn = unsafe extern "C" fn(*mut Said, u32, usize, usize, usize) -> *mut Said;

#[repr(C)]
struct Said {
    name: *const u8,
    name_length: usize,
    text: *const u8,
    text_length: usize,
}

static FILL: OnceLock<FillFn> = OnceLock::new();
static SAID: OnceLock<SaidFn> = OnceLock::new();
static LABEL: OnceLock<SaidFn> = OnceLock::new();
/// Where a message has its id, and a row its kind.
static AT: OnceLock<[usize; 2]> = OnceLock::new();
static ASKED: OnceLock<fn(u64) -> bool> = OnceLock::new();

thread_local! {
    /// Whether the label being made is for a group of ours.
    static LABELLING: Cell<bool> = const { Cell::new(false) };
}

/// Has `deleted` tell of each message whether it is deleted and to be collapsed. It is
/// asked on Discord's own threads, whenever a message is new or has changed.
pub fn collapse(deleted: fn(message: u64) -> bool) {
    let _ = ASKED.set(deleted);
}

pub(crate) static PATCH: Patch<(Groups, usize)> = Patch {
    name: "Collapsed messages",
    find: |discord| Ok((groups::find(discord.index)?, discord.messages()?.id)),
    replacement: &[
        function(|(found, _)| found.fill, &FILL, fill_detour),
        function(|(found, _)| found.said, &SAID, said_detour),
        function(|(found, _)| found.label, &LABEL, label_detour),
    ],
    ready: |(found, id)| {
        let _ = AT.set([id, found.kind]);
        Ok(())
    },
    ..Patch::BASE
};

unsafe extern "C" fn fill_detour(
    out: *mut u8,
    client: *const c_void,
    message: *const u8,
    a3: *const c_void,
    a4: *const c_void,
    a5: *const c_void,
) -> *mut u8 {
    // SAFETY: Discord's own arguments, of which `message` is live and `out` filled then.
    unsafe {
        let result = FILL.wait()(out, client, message, a3, a4, a5);
        let [id, kind] = *AT.wait();
        let id = message.add(id).cast::<u64>().read_unaligned();
        let asked = || ASKED.get().is_some_and(|asked| asked(id));
        if guard::allowed(guard::Part::Groups) && std::panic::catch_unwind(asked).unwrap_or(false) {
            static COLLAPSED: Once = Once::new();
            COLLAPSED.call_once(|| eprintln!("[waveycord] A message was collapsed."));
            guard::acting(guard::Part::Groups);
            out.add(kind).write(OURS);
        }
        result
    }
}

unsafe extern "C" fn label_detour(
    out: *mut Said,
    kind: u32,
    count: usize,
    names: usize,
    length: usize,
) -> *mut Said {
    if kind as u8 != OURS {
        return unsafe { LABEL.wait()(out, kind, count, names, length) };
    }
    LABELLING.set(true);
    let result = unsafe { LABEL.wait()(out, OF_BLOCKED, count, names, length) };
    LABELLING.set(false);
    result
}

unsafe extern "C" fn said_detour(
    out: *mut Said,
    kind: u32,
    count: usize,
    names: usize,
    length: usize,
) -> *mut Said {
    let ours = kind as u8 == OURS || LABELLING.get();
    let kind = if ours { OF_BLOCKED } else { kind };
    // SAFETY: Discord's own arguments. The name and the text it gives are never freed.
    unsafe {
        let result = SAID.wait()(out, kind, count, names, length);
        let said = &mut *out;
        if ours && std::slice::from_raw_parts(said.name, said.name_length) == BLOCKED {
            // No language of Discord's has this name, so the text is what shows.
            (said.name, said.name_length) = (NAME.as_ptr(), NAME.len());
            (said.text, said.text_length) = (TEXT.as_ptr(), TEXT.len());
        }
        result
    }
}
