//! What tells a request apart at a glance.

/// The last part of an address and what is asked of it, or who is asked if that is all.
pub(super) fn name(address: &str) -> &str {
    let (path, _) = address.split_once('?').unwrap_or((address, ""));
    let path = path.trim_end_matches('/');
    let start = path.rfind('/').map_or(0, |at| at + 1);
    &address[start..]
}

/// Whether a request got no answer, or one that says that it failed.
pub(super) fn failed(status: &str) -> bool {
    !status.starts_with(['1', '2', '3'])
}

#[cfg(test)]
mod tests {
    use super::{failed, name};

    #[test]
    fn names_are_the_last_part() {
        assert_eq!(name("a.b/api/v9/messages?limit=5/0"), "messages?limit=5/0");
        assert_eq!(name("a.b/api/v9/ack"), "ack");
        assert_eq!(name("a.b/api/"), "api/");
        assert_eq!(name("a.b"), "a.b");
        assert!(failed("404") && failed("ERR") && !failed("204"));
    }
}
