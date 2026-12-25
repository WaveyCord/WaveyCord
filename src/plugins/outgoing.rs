//! The messages the user sends, on their way out.
use crate::api::http::Outgoing;
use serde_json::Value;

/// The body of `request` if it sends or edits a message.
pub fn message(request: &Outgoing<'_>) -> Option<Value> {
    let path = request.path()?;
    let sends = match request.method {
        "POST" => sends(path),
        "PATCH" => edits(path),
        _ => false,
    };
    sends.then(|| serde_json::from_slice(request.body).ok())?
}

/// Whether a `POST` to `path` sends a message.
pub fn sends(path: &str) -> bool {
    parts(path).is_some_and(|parts| matches!(parts[..], ["messages"]))
}

/// Whether a `PATCH` to `path` edits one.
fn edits(path: &str) -> bool {
    parts(path).is_some_and(|parts| matches!(parts[..], ["messages", id] if is_id(id)))
}

/// What comes after a channel's id in `path`.
pub fn parts(path: &str) -> Option<Vec<&str>> {
    let path = path.split('?').next()?.strip_prefix("/channels/")?;
    let mut parts = path.split('/');
    parts.next().filter(|id| is_id(id))?;
    Some(parts.collect())
}

fn is_id(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_messages_count_as_messages() {
        assert!(sends("/channels/123/messages"));
        assert!(sends("/channels/123/messages?x=1"));
        assert!(edits("/channels/123/messages/456"));
        for path in [
            "/channels/123/messages/456",
            "/channels/123/messages/456/ack",
            "/channels/123/messages/search",
            "/channels/@me/messages",
            "/channels//messages",
            "/channels/123/typing",
            "/users/123/messages",
        ] {
            assert!(!sends(path), "{path}");
        }
        assert!(!edits("/channels/123/messages/ack"));
    }
}
