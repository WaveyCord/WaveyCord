//! Composing and applying outgoing HTTP intercept actions.
use super::{
    Action, Intercept, MADE_WITH, Outgoing, SUPER_PROPERTIES, api_path,
    memory::{BYTES, HEAP, NO_BODY, Request as Raw, Shared},
    reply,
};
use std::sync::PoisonError;

/// What `intercepts` make of `outgoing` together.
pub(super) fn decide(intercepts: &[Intercept], outgoing: &Outgoing<'_>) -> Action {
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
pub(super) fn note(headers: &[(String, String)]) {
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
pub(super) unsafe fn apply(action: Action, url: &str, request: &mut Raw) {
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
