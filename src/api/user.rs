//! Who is signed in. Discord itself is asked, with the function that all of it uses.
use crate::engine::{
    find::{read, user},
    patch::{Patch, function, keep},
};
use std::{
    cell::Cell,
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

/// Which account a client is for, in two words.
pub(super) type Account = [usize; 2];
/// `client(account, account, app) -> &client`.
type ClientFn = unsafe extern "C" fn(usize, usize, usize) -> usize;
/// `current(&client) -> Option<u64>`.
type CurrentFn = unsafe extern "C" fn(usize) -> Asked;

/// An `Option<u64>`, as it is given back.
#[repr(C)]
struct Asked {
    any: u64,
    id: u64,
}

/// How long an answer is kept, in milliseconds. Someone else may sign in.
const KEPT: u64 = 1000;

static CLIENT: OnceLock<ClientFn> = OnceLock::new();
static CURRENT: OnceLock<CurrentFn> = OnceLock::new();
/// The id of the user, zero if there is none, and when Discord was asked for it.
static USER: AtomicU64 = AtomicU64::new(0);
static ASKED: AtomicU64 = AtomicU64::new(0);

thread_local! {
    /// The account that this thread last asked the client of.
    static ACCOUNT: Cell<Option<Account>> = const { Cell::new(None) };
}

/// The id of the signed-in user. There is none until Discord has drawn its first screen.
pub fn current() -> Option<u64> {
    let id = USER.load(Ordering::Relaxed);
    (id != 0).then_some(id)
}

pub(super) fn account() -> Option<Account> {
    ACCOUNT.get()
}

pub(super) static CLIENTS: Patch<usize> = Patch {
    name: "The client of an account",
    plugins: &[
        "MessageLogger",
        "PlatformIndicators",
        "ReadAllNotificationsButton",
    ],
    find: |discord| read::find(discord.index).map(|found| found.client),
    replacement: &[function(|found| *found, &CLIENT, client_detour)],
    ..Patch::BASE
};

pub(super) static PATCH: Patch<usize> = Patch {
    name: "The current user",
    plugins: &["MessageLogger", "PlatformIndicators"],
    find: |discord| user::find(discord.index),
    replacement: &[keep(|found| *found, &CURRENT)],
    ..Patch::BASE
};

unsafe extern "C" fn client_detour(first: usize, second: usize, app: usize) -> usize {
    let _ = ACCOUNT.try_with(|account| account.set(Some([first, second])));
    let client = unsafe { CLIENT.wait()(first, second, app) };
    if client != 0 {
        // SAFETY: the live client that was just given out, which is asked for its state
        // like this right after.
        unsafe { ask(client) };
    }
    client
}

/// Asks `client` who is signed in, unless that was just done.
unsafe fn ask(client: usize) {
    let Some(current) = CURRENT.get() else {
        return;
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64);
    if now.saturating_sub(ASKED.load(Ordering::Relaxed)) < KEPT {
        return;
    }
    ASKED.store(now, Ordering::Relaxed);
    let asked = unsafe { current(client) };
    let id = if asked.any == 0 { 0 } else { asked.id };
    // Once, so the terminal tells that this works. The id itself stays out of it.
    if USER.swap(id, Ordering::Relaxed) == 0 && id != 0 {
        eprintln!("[waveycord] The current user is known.");
    }
}
