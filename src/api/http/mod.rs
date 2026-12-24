//! Discord's own REST client.
//!
//! Every request of Discord's goes through one transport. [`send`] hands it
//! requests of ours, which leave as Discord's own do: on its connections, with
//! the headers it made. [`intercept`] sees each request before it leaves.
mod client;
pub(super) mod memory;

use crate::engine::{find::http::Http, hook};
use client::{CLIENT, Client, SendFn};
use memory::{BYTES, HEAP, Heap, NO_BODY, Object, Request as Raw, Shared};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{PoisonError, RwLock},
};

pub(super) use client::drive;

/// Headers plugins never get to see: whoever holds one can act as the user. The
/// standard ones that carry credentials are never listed in the first place.
const SECRET: [&str; 2] = ["x-discord-mfa-authorization", "x-fingerprint"];
const SUPER_PROPERTIES: &str = "x-super-properties";

/// A request to Discord's API.
pub struct Request {
    /// `GET`, `POST`, `PUT`, `PATCH` or `DELETE`.
    pub method: &'static str,
    /// Below the API's base, like `/users/@me`, with any query.
    pub path: String,
    pub body: Option<serde_json::Value>,
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    /// The body as JSON.
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// One of Discord's requests, about to leave.
pub struct Outgoing<'a> {
    pub method: &'a str,
    pub url: &'a str,
    /// Without those that would let their reader act as the user.
    pub headers: &'a [(String, String)],
    pub body: &'a [u8],
}

impl Outgoing<'_> {
    /// Its path below the API's base, if it goes to the API.
    pub fn path(&self) -> Option<&str> {
        api_path(self.url)
    }
}

/// What becomes of one of Discord's requests.
pub enum Action {
    Pass,
    /// It fails without reaching the network. Discord may try a message again.
    Block,
    /// It leaves with another path below the API's base, another body, or both.
    Change {
        path: Option<String>,
        body: Option<Vec<u8>>,
    },
}

pub type Intercept = fn(&Outgoing<'_>) -> Action;

static INTERCEPTS: RwLock<Vec<Intercept>> = RwLock::new(Vec::new());

/// Has `intercept` decide on every request of Discord's. The first that does not
/// let it pass wins. It runs on Discord's network threads, so it must be quick.
/// Requests from [`send`] are not intercepted.
pub fn intercept(intercept: Intercept) {
    INTERCEPTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(intercept);
}

/// Sends `request` as the signed-in user through Discord's own client, and gives
/// `done` the answer on another thread.
pub fn send(request: Request, done: impl FnOnce(Result<Response, String>) + Send + 'static) {
    let Request { method, path, body } = request;
    if !below_base(&path) {
        let error = format!("{path} is not a path below the API's base");
        std::thread::spawn(move || done(Err(error)));
        return;
    }
    let body = body.map(|body| body.to_string().into_bytes());
    client::send(method, &path, body, Box::new(done));
}

/// `X-Super-Properties` as Discord's client made it, in Base64. `None` until the
/// client has sent a request.
pub fn super_properties() -> Option<String> {
    client::super_properties()
}

/// Whether `path` can only name something below the API's base.
fn below_base(path: &str) -> bool {
    path.starts_with('/') && !path.contains("..") && !path.contains(['#', '\\'])
}

/// `url`'s path below the base of Discord's API, with its query.
fn api_path(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    if host != "discord.com" && !host.ends_with(".discord.com") {
        return None;
    }
    let version = path.strip_prefix("/api/v")?;
    let end = version.find('/')?;
    version[..end]
        .bytes()
        .all(|byte| byte.is_ascii_digit())
        .then(|| &version[end..])
}

pub(super) fn install(found: Http) -> Result<(), String> {
    // SAFETY: Discord's threads have not started. The located functions have
    // these signatures, and the detour forwards every request.
    unsafe {
        let original = hook::entry(found.send, send_detour as *const () as usize)?;
        let _ = HEAP.set(Heap {
            alloc: std::mem::transmute::<usize, unsafe extern "C" fn(usize, usize) -> *mut u8>(
                found.alloc,
            ),
            free: std::mem::transmute::<usize, unsafe extern "C" fn(*mut u8, usize, usize)>(
                found.free,
            ),
        });
        let _ = CLIENT.set(Client {
            send: std::mem::transmute::<usize, SendFn>(original),
            poll: found.poll,
            drop_answer: found.drop,
            transport: found.transport,
        });
    }
    Ok(())
}

/// `send(&transport, request) -> future`, which takes the request over.
unsafe extern "C" fn send_detour(transport: *const c_void, request: *mut c_void) -> Object {
    let client = CLIENT.wait();
    if !request.is_null() {
        // SAFETY: the live request Discord hands its transport.
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            inspect(transport, request.cast());
        }));
    }
    unsafe { (client.send)(transport, request) }
}

/// Shows `request` to the client and the intercepts, and does what they decide.
///
/// # Safety
/// Both are what Discord hands its transport, before the request is sent.
unsafe fn inspect(transport: *const c_void, live: *mut Raw) {
    let (action, url) = unsafe {
        let request = &*live;
        let Ok(url) = std::str::from_utf8(request.url.bytes()) else {
            return;
        };
        client::sample(transport, request, url);
        let intercepts = INTERCEPTS.read().unwrap_or_else(PoisonError::into_inner);
        if intercepts.is_empty() {
            return;
        }
        let method = match request.method[0] {
            1 => "GET",
            2 => "POST",
            3 => "PUT",
            4 => "DELETE",
            8 => "PATCH",
            _ => "OTHER",
        };
        let mut headers = request.headers.list();
        headers.retain(|(name, _)| !SECRET.contains(&name.as_str()));
        let body = if request.body.kind == BYTES {
            request.body.bytes.bytes()
        } else {
            &[]
        };
        let outgoing = Outgoing {
            method,
            url,
            headers: &headers,
            body,
        };
        let action = intercepts
            .iter()
            .map(|intercept| intercept(&outgoing))
            .find(|action| !matches!(action, Action::Pass))
            .unwrap_or(Action::Pass);
        // Owned, as the action may rewrite the URL it was read from.
        (action, url.to_owned())
    };
    unsafe { apply(action, &url, &mut *live) };
}

/// Does `action` to the live `request` to `url`. One that cannot be changed as
/// asked is blocked rather than sent as it was.
///
/// # Safety
/// `request` is whole.
unsafe fn apply(action: Action, url: &str, request: &mut Raw) {
    let target = &mut request.url;
    let (path, body) = match action {
        Action::Pass => return,
        // The transport fails an empty URL before it connects.
        Action::Block => {
            target.length = 0;
            return;
        }
        Action::Change { path, body } => (path, body),
    };
    let Some(heap) = HEAP.get() else {
        target.length = 0;
        return;
    };
    if let Some(path) = path {
        // Only below the same base, so the user's credentials stay with Discord.
        let Some(old) = api_path(url).filter(|_| path.starts_with('/') && !path.contains(".."))
        else {
            target.length = 0;
            return;
        };
        let new = url[..url.len() - old.len()].to_owned() + &path;
        unsafe { target.replace(heap, new.as_bytes()) };
    }
    if let Some(body) = body {
        match request.body.kind {
            BYTES => unsafe { request.body.bytes.release() },
            NO_BODY => request.body.kind = BYTES,
            _ => {
                target.length = 0;
                return;
            }
        }
        // SAFETY: what was there is let go of, or never was anything.
        unsafe { (&raw mut request.body.bytes).write(Shared::new(body)) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_discords_api_has_api_paths() {
        assert_eq!(
            api_path("https://canary.discord.com/api/v9/users/@me?x=1"),
            Some("/users/@me?x=1")
        );
        assert_eq!(api_path("https://discord.com/api/v10/a"), Some("/a"));
        for url in [
            "https://evil.com/api/v9/a",
            "https://evildiscord.com/api/v9/a",
            "https://discord.com.evil.com/api/v9/a",
            "http://discord.com/api/v9/a",
            "https://discord.com/api/vx/a",
            "https://user@evil.com/discord.com/api/v9/a",
        ] {
            assert_eq!(api_path(url), None, "{url}");
        }
    }

    #[test]
    fn requests_stay_below_the_api_base() {
        assert!(below_base("/users/@me?x=1"));
        for path in ["users", "//..", "/a/../b", "/a#b", "/a\\b"] {
            assert!(!below_base(path), "{path}");
        }
    }
}
