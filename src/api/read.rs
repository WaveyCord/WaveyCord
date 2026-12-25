//! Marks servers as read as Discord's own menus do, which its server keeps.
use super::{App, http::memory::HEAP};
use crate::engine::{find::read::Read, hook};
use std::{cell::Cell, ffi::c_void, sync::OnceLock};

/// Which account a client is for, in two words.
type Account = [usize; 2];
/// `client(account, account, app) -> &client`.
type ClientFn = unsafe extern "C" fn(usize, usize, usize) -> usize;
/// `mark(&mut servers, from, account, account, app)`.
type MarkFn = unsafe extern "C" fn(*mut Servers, u32, usize, usize, *mut c_void);

/// A `Vec` of ids.
#[repr(C)]
struct Servers {
    room: usize,
    start: *mut u64,
    count: usize,
}

static CLIENT: OnceLock<ClientFn> = OnceLock::new();
static MARK: OnceLock<MarkFn> = OnceLock::new();

thread_local! {
    /// The account that this thread last asked the client of.
    static ACCOUNT: Cell<Option<Account>> = const { Cell::new(None) };
}

pub fn ready() -> bool {
    MARK.get().is_some()
}

/// Marks everything in `servers` as read. It is only called on the render thread.
pub fn servers(servers: &[u64], app: &App) -> Result<(), String> {
    /// From the server list, for Discord's statistics.
    const LIST: u32 = 0;
    let mark = MARK.get().ok_or("this build cannot be told to")?;
    let heap = HEAP.get().ok_or("Discord's allocator was not found")?;
    let [first, second] = ACCOUNT.get().ok_or("no account is known yet")?;
    if servers.is_empty() {
        return Ok(());
    }
    // SAFETY: Discord's own function, given a list from its own allocator to take over,
    // the account it is using, and the live app.
    unsafe {
        let start = heap.room::<u64>(servers.len());
        start.copy_from_nonoverlapping(servers.as_ptr(), servers.len());
        let mut list = Servers {
            room: servers.len(),
            start,
            count: servers.len(),
        };
        mark(&raw mut list, LIST, first, second, app.as_ptr());
    }
    Ok(())
}

pub(super) fn install(found: Read) -> Result<(), String> {
    // SAFETY: Discord's threads have not started, and the detour takes what the
    // located function does and forwards it.
    unsafe {
        let original = hook::entry(found.client, client_detour as *const () as usize)?;
        let _ = CLIENT.set(std::mem::transmute::<usize, ClientFn>(original));
        let _ = MARK.set(std::mem::transmute::<usize, MarkFn>(found.mark));
    }
    Ok(())
}

unsafe extern "C" fn client_detour(first: usize, second: usize, app: usize) -> usize {
    let _ = ACCOUNT.try_with(|account| account.set(Some([first, second])));
    unsafe { CLIENT.wait()(first, second, app) }
}
