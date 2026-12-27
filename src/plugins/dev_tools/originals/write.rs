//! Writes a request down for others to send: for a shell, and for a browser's console.
use super::{
    Original,
    secrets::{HIDDEN, mentions, private},
};
use crate::plugins::dev_tools::details::json;

/// What each program finds out by itself.
const OWN: [&str; 4] = ["content-length", "host", "connection", "transfer-encoding"];

fn headers(one: &Original, all: bool) -> impl Iterator<Item = (&str, &str)> {
    let sent = one
        .asked
        .iter()
        .filter(|(name, _)| !OWN.contains(&name.as_str()));
    sent.map(move |(name, value)| {
        let hide = !all && private(name);
        (name.as_str(), if hide { HIDDEN } else { value })
    })
}

fn body(one: &Original, all: bool) -> Option<String> {
    let body = one.request.as_deref()?;
    if all {
        return Some(body.to_owned());
    }
    match json::read(body) {
        Some(value) => Some(value.write(false)),
        None if mentions(body) => Some(HIDDEN.to_owned()),
        None => Some(body.to_owned()),
    }
}

pub(in super::super) fn curl(one: &Original, all: bool) -> String {
    let quoted = |text: &str| format!("'{}'", text.replace('\'', r"'\''"));
    let mut lines = vec![format!("curl {}", quoted(&one.address))];
    if !matches!(
        (one.method.as_str(), &one.request),
        ("GET", None) | ("POST", Some(_))
    ) {
        lines.push(format!("-X {}", quoted(&one.method)));
    }
    let headers = headers(one, all);
    lines
        .extend(headers.map(|(name, value)| format!("-H {}", quoted(&format!("{name}: {value}")))));
    if let Some(body) = body(one, all) {
        lines.push(format!("--data-raw {}", quoted(&body)));
    }
    lines.join(" \\\n  ")
}

pub(in super::super) fn fetch(one: &Original, all: bool) -> String {
    let quoted = |text: &str| serde_json::Value::from(text).to_string();
    let mut text = format!("fetch({}, {{\n", quoted(&one.address));
    let headers = headers(one, all)
        .map(|(name, value)| format!("    {}: {}", quoted(name), quoted(value)))
        .collect::<Vec<_>>();
    if !headers.is_empty() {
        text += &format!("  \"headers\": {{\n{}\n  }},\n", headers.join(",\n"));
    }
    if let Some(body) = body(one, all) {
        text += &format!("  \"body\": {},\n", quoted(&body));
    }
    text += &format!("  \"method\": {}\n}});", quoted(&one.method));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent() -> Original {
        let header = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        Original {
            method: "POST".into(),
            address: "https://a.b/c?d='e'".into(),
            asked: vec![
                header("authorization", "abc"),
                header("host", "a.b"),
                header("x", "y"),
            ],
            request: Some(r#"{"z":"it's","token":"t"}"#.into()),
            ..Original::default()
        }
    }

    #[test]
    fn what_is_private_only_shows_when_wanted() {
        let shown = curl(&sent(), true);
        assert_eq!(
            shown,
            "curl 'https://a.b/c?d='\\''e'\\''' \\\n  -H 'authorization: abc' \\\n  -H 'x: y' \\\n  \
             --data-raw '{\"z\":\"it'\\''s\",\"token\":\"t\"}'"
        );
        for hidden in [curl(&sent(), false), fetch(&sent(), false)] {
            assert!(
                !hidden.contains("abc") && hidden.contains(HIDDEN),
                "{hidden}"
            );
            assert!(
                !hidden.contains(r#""t""#) && !hidden.contains(r#"\"t\""#),
                "{hidden}"
            );
        }
    }

    #[test]
    fn a_console_can_read_it() {
        let text = fetch(&sent(), true);
        let options = text.split_once(", ").unwrap().1.strip_suffix(");").unwrap();
        let options: serde_json::Value = serde_json::from_str(options).unwrap();
        assert_eq!(options["headers"]["authorization"], "abc");
        assert_eq!(options["body"], r#"{"z":"it's","token":"t"}"#);
        assert_eq!(options["method"], "POST");
    }
}
