use super::{intercept::decide, *};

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
