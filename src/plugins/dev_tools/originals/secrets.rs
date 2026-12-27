//! What is private in requests, which only shows if the user wants it to.
use std::cell::Cell;

thread_local! {
    /// Not kept between runs, so that nobody shows theirs by accident later.
    static SHOWN: Cell<bool> = const { Cell::new(false) };
}

/// What shows in place of something private.
pub(in super::super) const HIDDEN: &str = "••••••";

pub(in super::super) fn shown() -> bool {
    SHOWN.get()
}

pub(in super::super) fn turn() {
    SHOWN.set(!SHOWN.get());
}

/// Whether a header or a field is private, by its name.
pub(in super::super) fn private(name: &str) -> bool {
    /// Anywhere in a name, without what is between its words.
    const PARTS: [&str; 13] = [
        "token",
        "secret",
        "password",
        "authorization",
        "cookie",
        "fingerprint",
        "sessionid",
        "ticket",
        "credential",
        "signature",
        "email",
        "phone",
        "backupcode",
    ];
    let name = name.chars().filter(char::is_ascii_alphanumeric);
    let name = name.collect::<String>().to_ascii_lowercase();
    PARTS.iter().any(|part| name.contains(part))
}

/// Whether a text that is no JSON may have something private in it.
pub(in super::super) fn mentions(text: &str) -> bool {
    text.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_' && letter != '-')
        .any(private)
}

#[cfg(test)]
mod tests {
    use super::{mentions, private};

    #[test]
    fn private_things_are_told_by_name() {
        for name in [
            "Authorization",
            "set-cookie",
            "X-Fingerprint",
            "session_id",
            "analytics_token",
        ] {
            assert!(private(name), "{name}");
        }
        for name in ["content-type", "id", "global_name", "x-discord-locale"] {
            assert!(!private(name), "{name}");
        }
        assert!(mentions("a=b&password=c"));
        assert!(!mentions("a=b&c=d"));
    }
}
