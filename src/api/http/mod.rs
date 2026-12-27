//! Discord's own REST client, as `HTTPUtils` was in the old one.
//!
//! [`send`] calls the function that Discord's own API client makes its requests
//! with. Every request then goes through one transport, where [`intercept`] sees
//! it before it leaves.
mod client;
mod hold;
pub(crate) mod memory;
mod reply;

use crate::engine::{
    find::http::{self, Http},
    patch::{Patch, function},
};
use client::{REQUESTS, RequestFn, Requests};
use memory::{BYTES, HEAP, Heap, NO_BODY, Object, Request as Raw, Shared};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Mutex, OnceLock, PoisonError, RwLock},
};

pub(super) use client::drive;
pub use reply::{Answer, asked};

/// `send(&transport, request) -> future`, which takes the request over.
type SendFn = unsafe extern "C" fn(*const c_void, *mut c_void) -> Object;

static SEND: OnceLock<SendFn> = OnceLock::new();
static REQUEST: OnceLock<RequestFn> = OnceLock::new();
static MADE_WITH: Mutex<Option<String>> = Mutex::new(None);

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
    /// Empty unless the status is a good one, as Discord keeps none then.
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
    /// It gets this answer, and never reaches the network.
    Answer(Answer),
    /// It waits, without holding up others, for what this decides on a thread of
    /// its own.
    Wait(Box<dyn FnOnce() -> Action + Send>),
}

pub type Intercept = fn(&Outgoing<'_>) -> Action;

static INTERCEPTS: RwLock<Vec<Intercept>> = RwLock::new(Vec::new());

/// Has `intercept` decide on every request of Discord's, as those before it left
/// it, until one blocks it. It runs on Discord's network threads, so it must be
/// quick. Requests from [`send`] come by too.
pub fn intercept(intercept: Intercept) {
    INTERCEPTS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .push(intercept);
}

/// Sends `request` as the signed-in user through Discord's own client, and gives
/// `done` the answer on another thread, whatever its status. An error means there
/// was no answer. Discord waits out rate limits first.
pub fn send(request: Request, done: impl FnOnce(Result<Response, String>) + Send + 'static) {
    let Request { method, path, body } = request;
    if !below_base(&path) {
        let error = format!("{path} is not a path below the API's base");
        std::thread::spawn(move || done(Err(error)));
        return;
    }
    client::send(method, path, body, Box::new(done));
}

/// `X-Super-Properties` as Discord's client made it, in Base64. `None` until the
/// client has sent a request.
pub fn super_properties() -> Option<String> {
    MADE_WITH
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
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

pub(crate) static PATCH: Patch<Http> = Patch {
    name: "HTTP requests",
    shared: true,
    find: |discord| http::find(discord.index),
    replacement: &[
        function(|found| found.send, &SEND, send_detour),
        function(|found| found.calls.request, &REQUEST, request_detour),
    ],
    ready: |found| {
        // SAFETY: the located functions have these signatures.
        unsafe {
            let _ = HEAP.set(Heap {
                alloc: std::mem::transmute::<usize, unsafe extern "C" fn(usize, usize) -> *mut u8>(
                    found.alloc,
                ),
                free: std::mem::transmute::<usize, unsafe extern "C" fn(*mut u8, usize, usize)>(
                    found.free,
                ),
            });
            let _ = REQUESTS.set(Requests::new(found.calls));
        }
        Ok(())
    },
    ..Patch::BASE
};

/// Learns the client that Discord makes requests with.
unsafe extern "C" fn request_detour(call: *mut u8) -> Object {
    unsafe {
        client::learn(call);
        REQUEST.wait()(call)
    }
}

/// `send(&transport, request) -> future`, which takes the request over.
unsafe extern "C" fn send_detour(transport: *const c_void, request: *mut c_void) -> Object {
    if !request.is_null() {
        // SAFETY: the live request Discord hands its transport.
        let held = catch_unwind(AssertUnwindSafe(|| unsafe {
            inspect(transport, request.cast())
        }));
        if let Ok(Some(held)) = held {
            return held;
        }
    }
    unsafe { SEND.wait()(transport, request) }
}

/// Shows `live` to the intercepts, and does what they decide. Where that is to wait,
/// this takes it over and gives the future to go on with.
///
/// # Safety
/// Both are what Discord sends with, before it does.
unsafe fn inspect(transport: *const c_void, live: *mut Raw) -> Option<Object> {
    let (action, url) = unsafe {
        let request = &*live;
        let url = std::str::from_utf8(request.url.bytes()).ok()?;
        let mut headers = request.headers.list();
        if api_path(url).is_some() {
            note(&headers);
        }
        let intercepts = INTERCEPTS.read().unwrap_or_else(PoisonError::into_inner);
        if intercepts.is_empty() {
            return None;
        }
        let method = match request.method[0] {
            1 => "GET",
            2 => "POST",
            3 => "PUT",
            4 => "DELETE",
            8 => "PATCH",
            _ => "OTHER",
        };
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
        let action = decide(&intercepts, &outgoing);
        // Owned, as the action may rewrite the URL it was read from.
        (action, url.to_owned())
    };
    if let Action::Wait(decide) = action {
        return unsafe { hold::hold(transport, live, url, decide) };
    }
    unsafe { apply(action, &url, &mut *live) };
    None
}

/// What `intercepts` make of `outgoing` together.
fn decide(intercepts: &[Intercept], outgoing: &Outgoing<'_>) -> Action {
    let mut left = intercepts;
    while let Some((intercept, rest)) = left.split_first() {
        match intercept(outgoing) {
            Action::Pass => left = rest,
            action => return go_on(action, rest, outgoing),
        }
    }
    Action::Pass
}

/// Has the `rest` decide on what `action` makes of `outgoing`.
fn go_on(action: Action, rest: &[Intercept], outgoing: &Outgoing<'_>) -> Action {
    let (path, body) = match action {
        Action::Pass => return decide(rest, outgoing),
        Action::Block | Action::Answer(_) => return action,
        Action::Change { path, body } => (path, body),
        Action::Wait(wait) => {
            let (method, url) = (outgoing.method.to_owned(), outgoing.url.to_owned());
            let (headers, body) = (outgoing.headers.to_vec(), outgoing.body.to_vec());
            let rest = rest.to_vec();
            return Action::Wait(Box::new(move || {
                let outgoing = Outgoing {
                    method: &method,
                    url: &url,
                    headers: &headers,
                    body: &body,
                };
                let mut action = go_on(wait(), &rest, &outgoing);
                // This is the thread that waits.
                while let Action::Wait(wait) = action {
                    action = wait();
                }
                action
            }));
        }
    };
    let url = match (&path, outgoing.path()) {
        (Some(path), Some(old)) => {
            let base = outgoing.url.len() - old.len();
            Some(outgoing.url[..base].to_owned() + path)
        }
        _ => None,
    };
    let next = Outgoing {
        url: url.as_deref().unwrap_or(outgoing.url),
        body: body.as_deref().unwrap_or(outgoing.body),
        ..*outgoing
    };
    let later = decide(rest, &next);
    merge(path, body, later)
}

/// `later` with what it leaves alone as changed before it.
fn merge(path: Option<String>, body: Option<Vec<u8>>, later: Action) -> Action {
    match later {
        Action::Pass => Action::Change { path, body },
        Action::Block | Action::Answer(_) => later,
        Action::Change {
            path: new_path,
            body: new_body,
        } => Action::Change {
            path: new_path.or(path),
            body: new_body.or(body),
        },
        Action::Wait(wait) => Action::Wait(Box::new(move || merge(path, body, wait()))),
    }
}

/// Keeps the properties that Discord's client describes itself with.
fn note(headers: &[(String, String)]) {
    let Some((_, value)) = headers.iter().find(|(name, _)| name == SUPER_PROPERTIES) else {
        return;
    };
    let mut known = MADE_WITH.lock().unwrap_or_else(PoisonError::into_inner);
    if known.as_ref() != Some(value) {
        *known = Some(value.clone());
    }
}

/// Does `action` to the live `request` to `url`. One that cannot be changed as
/// asked is blocked rather than sent as it was.
///
/// # Safety
/// `request` is whole.
unsafe fn apply(action: Action, url: &str, request: &mut Raw) {
    let target = &mut request.url;
    let (path, body) = match action {
        // What waited may not wait again.
        Action::Pass | Action::Wait(_) => return,
        // The transport fails an empty URL before it connects.
        Action::Block => {
            target.length = 0;
            return;
        }
        Action::Answer(answer) => {
            match (reply::address(url, answer), HEAP.get()) {
                (Some(address), Some(heap)) => unsafe {
                    target.replace(heap, address.as_bytes());
                },
                _ => target.length = 0,
            }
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
    fn intercepts_build_on_each_other() {
        fn add(outgoing: &Outgoing<'_>, text: &str) -> Action {
            let body = [outgoing.body, text.as_bytes()].concat();
            Action::Change {
                path: None,
                body: Some(body),
            }
        }
        let first: Intercept = |outgoing| add(outgoing, "a");
        let moves: Intercept = |_| Action::Change {
            path: Some("/moved".into()),
            body: None,
        };
        let waits: Intercept = |outgoing| {
            let body = [outgoing.body, b"b"].concat();
            Action::Wait(Box::new(move || Action::Change {
                path: None,
                body: Some(body),
            }))
        };
        let last: Intercept = |outgoing| match outgoing.path() {
            Some("/moved") => add(outgoing, "c"),
            _ => Action::Block,
        };
        let request = Outgoing {
            method: "POST",
            url: "https://discord.com/api/v9/a",
            headers: &[],
            body: b"-",
        };
        let done = |intercepts: &[Intercept]| {
            let mut action = decide(intercepts, &request);
            while let Action::Wait(wait) = action {
                action = wait();
            }
            match action {
                Action::Change { path, body } => (path, body),
                _ => (None, None),
            }
        };
        let (path, body) = done(&[first, moves, waits, last]);
        assert_eq!(path.as_deref(), Some("/moved"));
        assert_eq!(body.as_deref(), Some(&b"-abc"[..]));
        assert_eq!(done(&[first, waits, last]), (None, None));
        assert!(matches!(
            decide(&[|_| Action::Pass], &request),
            Action::Pass
        ));
    }

    #[test]
    fn requests_stay_below_the_api_base() {
        assert!(below_base("/users/@me?x=1"));
        for path in ["users", "//..", "/a/../b", "/a#b", "/a\\b"] {
            assert!(!below_base(path), "{path}");
        }
    }
}
