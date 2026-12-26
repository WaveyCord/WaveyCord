//! Marks servers as read as Discord's own menus do, which its server keeps.
use super::{App, http::memory::HEAP, user};
use crate::engine::{
    find::read::{self, Read},
    patch::{Patch, keep},
};
use std::{ffi::c_void, sync::OnceLock};

/// `mark(&mut servers, from, account, account, app)`.
type MarkFn = unsafe extern "C" fn(*mut Servers, u32, usize, usize, *mut c_void);

/// A `Vec` of ids.
#[repr(C)]
struct Servers {
    room: usize,
    start: *mut u64,
    count: usize,
}

static MARK: OnceLock<MarkFn> = OnceLock::new();

pub fn ready() -> bool {
    MARK.get().is_some()
}

/// Marks everything in `servers` as read. It is only called on the render thread.
pub fn servers(servers: &[u64], app: &App) -> Result<(), String> {
    /// From the server list, for Discord's statistics.
    const LIST: u32 = 0;
    let mark = MARK.get().ok_or("this build cannot be told to")?;
    let heap = HEAP.get().ok_or("Discord's allocator was not found")?;
    let [first, second] = user::account().ok_or("no account is known yet")?;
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

pub(super) static PATCH: Patch<Read> = Patch {
    name: "Marking servers as read",
    plugins: &["ReadAllNotificationsButton"],
    find: |discord| read::find(discord.index),
    replacement: &[keep(|found| found.mark, &MARK)],
    ..Patch::BASE
};
