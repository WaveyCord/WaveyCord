//! Discord's own REST client.
//!
//! Every request of Discord's goes through one transport. [`send`] hands it
//! requests of ours, which leave as Discord's own do: on its connections, with
//! the headers it made. [`intercept`] sees each request before it leaves.
mod outgoing;
pub(super) mod raw;

use phoenix_hook::image::Image;
use phoenix_sigs::{
    index::Index,
    locate::http::{
        HttpTransport, PluginRequests, ResponseLayout, http_transport, plugin_requests,
    },
};
use raw::{Fields, HostRequest, INSTALLED, Installed, RawPinnedFuture, SendFn, StreamedPollFn};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Mutex, PoisonError, RwLock},
};

/// Headers plugins never get to see: whoever holds one can act as the user.
const SECRET: [&str; 5] = [
    "authorization",
    "cookie",
    "proxy-authorization",
    "x-discord-mfa-authorization",
    "x-fingerprint",
];
/// Headers about one request, which another does not take over.
const OWN: [&str; 6] = [
    "content-type",
    "content-length",
    "referer",
    "x-audit-log-reason",
    "x-context-properties",
    "x-failed-requests",
];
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

/// How the signed-in client's requests look, from the last one it sent.
struct Session {
    /// The API's base, like `https://discord.com/api/v9`.
    base: String,
    headers: Vec<(String, String)>,
}

pub struct Found {
    transport: HttpTransport,
    requests: PluginRequests,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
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
    std::thread::spawn(move || done(send_now(request)));
}

/// `X-Super-Properties` as Discord's client made it, in Base64. `None` until the
/// client has sent its first request.
pub fn super_properties() -> Option<String> {
    let session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, value) = session
        .as_ref()?
        .headers
        .iter()
        .find(|(name, _)| name == SUPER_PROPERTIES)?;
    Some(value.clone())
}

fn send_now(request: Request) -> Result<Response, String> {
    let Request { method, path, body } = request;
    if !path.starts_with('/') || path.contains("..") || path.contains(['#', '\\']) {
        return Err(format!("{path} is not a path below the API's base"));
    }
    let (url, mut headers) = {
        let session = SESSION.lock().unwrap_or_else(PoisonError::into_inner);
        let session = session.as_ref().ok_or("not signed in")?;
        (session.base.clone() + &path, session.headers.clone())
    };
    let body = body.map(|body| body.to_string().into_bytes());
    if body.is_some() {
        headers.push(("content-type".to_owned(), "application/json".to_owned()));
    }
    let mut response = outgoing::send(method, &url, headers, body.unwrap_or_default())?;
    response.headers.retain(|(name, _)| name != "set-cookie");
    Ok(response)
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

pub(super) fn locate(index: &Index<'_>) -> Result<Found, String> {
    let transport = http_transport(index)?;
    let requests = plugin_requests(index, &transport)?;
    Ok(Found {
        transport,
        requests,
    })
}

pub(super) fn install(image: &'static Image<'static>, found: Found) -> Result<(), String> {
    let Found {
        transport,
        requests,
    } = found;
    let ResponseLayout::Streamed { status } = transport.response? else {
        return Err("responses are not streamed".into());
    };
    let (Some(alloc), Some(dealloc)) = (transport.host_alloc, transport.host_dealloc) else {
        return Err("Discord's allocator was not found".into());
    };
    // SAFETY: Discord's threads have not started. The located functions have
    // these signatures, and the detour forwards every request.
    unsafe {
        let original = image
            .hook_entry(transport.send_fn, send_detour as *const () as usize)
            .map_err(|error| error.to_string())?;
        let _ = INSTALLED.set(Installed {
            send: std::mem::transmute::<usize, SendFn>(original),
            request: transport.request,
            poll: std::mem::transmute::<usize, StreamedPollFn>(transport.poll_fn),
            status,
            host_alloc: std::mem::transmute::<usize, raw::HostAllocFn>(alloc),
            host_dealloc: std::mem::transmute::<usize, raw::HostDeallocFn>(dealloc),
        });
    }
    outgoing::install(&requests);
    Ok(())
}

/// `send(&transport, request) -> future`, which takes the request over.
unsafe fn send_detour(transport: *const c_void, request: *mut c_void) -> RawPinnedFuture {
    let installed = INSTALLED.wait();
    if !request.is_null() {
        // SAFETY: the live request Discord hands its transport.
        let _ = catch_unwind(AssertUnwindSafe(|| unsafe {
            let fields = raw::fields(request, installed.request);
            outgoing::observe(transport, request, &fields);
            remember(&fields);
            let action = decide(&fields);
            apply(
                action,
                &fields.url,
                &mut HostRequest::at(request, installed.request),
            );
        }));
    }
    unsafe { (installed.send)(transport, request) }
}

/// Keeps how `fields`, one of Discord's own API requests, looks.
fn remember(fields: &Fields<'_>) {
    let Some(path) = api_path(&fields.url) else {
        return;
    };
    let has = |wanted: &str| fields.headers.iter().any(|(name, _)| name == wanted);
    if !has("authorization") || !has(SUPER_PROPERTIES) {
        return;
    }
    let headers = fields
        .headers
        .iter()
        .filter(|(name, _)| !OWN.contains(&name.as_str()) && !name.starts_with("x-captcha"))
        .cloned()
        .collect();
    *SESSION.lock().unwrap_or_else(PoisonError::into_inner) = Some(Session {
        base: fields.url[..fields.url.len() - path.len()].to_owned(),
        headers,
    });
}

fn decide(fields: &Fields<'_>) -> Action {
    let intercepts = INTERCEPTS.read().unwrap_or_else(PoisonError::into_inner);
    if intercepts.is_empty() {
        return Action::Pass;
    }
    let headers = fields
        .headers
        .iter()
        .filter(|(name, _)| !SECRET.contains(&name.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    let request = Outgoing {
        method: &fields.method,
        url: &fields.url,
        headers: &headers,
        body: fields.body,
    };
    intercepts
        .iter()
        .map(|intercept| intercept(&request))
        .find(|action| !matches!(action, Action::Pass))
        .unwrap_or(Action::Pass)
}

/// Does `action` to the live `request` to `url`. One that cannot be changed as
/// asked is blocked rather than sent as it was.
fn apply(action: Action, url: &str, request: &mut HostRequest<'_>) {
    let (path, body) = match action {
        Action::Pass => return,
        Action::Block => {
            // The transport fails an empty URL before it connects.
            request.url.len = 0;
            return;
        }
        Action::Change { path, body } => (path, body),
    };
    if let Some(path) = path {
        // Only below the same base, so the user's credentials stay with Discord.
        let target = api_path(url)
            .filter(|_| path.starts_with('/') && !path.contains(".."))
            .map(|old| url[..url.len() - old.len()].to_owned() + &path);
        if !target.is_some_and(|target| raw::set_url(request, &target)) {
            request.url.len = 0;
            return;
        }
    }
    if let Some(body) = body {
        raw::replace_body(request, body);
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
        for path in ["users", "//..", "/a/../b", "/a#b"] {
            let request = Request {
                method: "GET",
                path: path.into(),
                body: None,
            };
            assert!(send_now(request).is_err_and(|error| error.contains("not a path")));
        }
    }
}
