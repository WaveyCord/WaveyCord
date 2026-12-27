//! The lines that JSON shows as: one for each value that nothing closed is around.
use super::json::Json;
use crate::plugins::dev_tools::originals::secrets::HIDDEN;
use std::collections::HashSet;

/// Where a value is, from the outermost on.
pub(super) type Path = Vec<usize>;

pub(super) struct Line<'a> {
    pub(super) path: Path,
    /// The name of a field, or the place in a list.
    pub(super) name: Option<String>,
    pub(super) value: &'a Json,
    /// It is private, and not to be shown.
    pub(super) hidden: bool,
    /// `None` if there is nothing to open.
    pub(super) open: Option<bool>,
}

/// Longer ones show in part until they are opened.
pub(super) const LONG: usize = 160;

/// What of `json` shows. All but the outermost starts closed, and those `turned` are the
/// other way.
pub(super) fn lines<'a>(json: &'a Json, turned: &HashSet<Path>, all: bool) -> Vec<Line<'a>> {
    let mut out = Vec::new();
    add(json, None, Vec::new(), turned, all, &mut out);
    out
}

fn add<'a>(
    value: &'a Json,
    name: Option<String>,
    path: Path,
    turned: &HashSet<Path>,
    all: bool,
    out: &mut Vec<Line<'a>>,
) {
    let hidden = !all && name.as_ref().is_some_and(|name| value.hides(name));
    let opens = match value {
        Json::Text(text) => text.chars().count() > LONG && !hidden,
        _ => value.count().is_some_and(|count| count > 0),
    };
    let open = opens.then(|| path.is_empty() != turned.contains(&path));
    out.push(Line {
        path: path.clone(),
        name,
        value,
        hidden,
        open,
    });
    if open != Some(true) {
        return;
    }
    let mut inner = |at: usize, name: String, value: &'a Json| {
        let path = [&path[..], &[at]].concat();
        add(value, Some(name), path, turned, all, out);
    };
    match value {
        Json::List(list) => {
            for (at, one) in list.iter().enumerate() {
                inner(at, at.to_string(), one);
            }
        }
        Json::Fields(fields) => {
            for (at, (name, one)) in fields.iter().enumerate() {
                inner(at, name.clone(), one);
            }
        }
        _ => {}
    }
}

/// What is in `value`, in few words.
pub(super) fn glance(value: &Json, all: bool) -> String {
    const LONGEST: usize = 90;
    let brief = |value: &Json| match value {
        Json::Plain(text) => text.clone(),
        Json::Text(text) => format!("\"{}\"", part(text, 24)),
        Json::List(list) if list.is_empty() => "[]".into(),
        Json::List(_) => "[…]".into(),
        Json::Fields(fields) if fields.is_empty() => "{}".into(),
        Json::Fields(_) => "{…}".into(),
    };
    let mut said = String::new();
    let mut say = |one: String| {
        if said.chars().count() > LONGEST {
            said.push('…');
            return false;
        }
        if !said.is_empty() {
            said.push_str(", ");
        }
        said.push_str(&one);
        true
    };
    match value {
        Json::List(list) => {
            let _ = list.iter().all(|one| say(brief(one)));
            format!("({}) [{said}]", list.len())
        }
        Json::Fields(fields) => {
            let _ = fields.iter().all(|(name, one)| {
                let hidden = !all && one.hides(name);
                let one = if hidden { HIDDEN.into() } else { brief(one) };
                say(format!("{name}: {one}"))
            });
            format!("{{{said}}}")
        }
        other => brief(other),
    }
}

/// The start of `text` on one line, as long as `longest` allows.
pub(super) fn part(text: &str, longest: usize) -> String {
    let mut out = String::new();
    for (at, letter) in text.chars().enumerate() {
        if at == longest {
            out.push('…');
            break;
        }
        match letter {
            '\n' => out.push('↵'),
            letter if letter.is_control() => out.push(' '),
            letter => out.push(letter),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{super::json::read, glance, lines};
    use std::collections::HashSet;

    #[test]
    fn only_what_is_open_has_lines() {
        let json = read(r#"{"a":[1,2],"b":{},"token":"x"}"#).unwrap();
        let names = |turned: &HashSet<_>| {
            let lines = lines(&json, turned, false);
            lines
                .iter()
                .map(|line| line.name.clone().unwrap_or_default())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&HashSet::new()), ["", "a", "b", "token"]);
        assert_eq!(
            names(&HashSet::from([vec![0]])),
            ["", "a", "0", "1", "b", "token"]
        );
        assert_eq!(names(&HashSet::from([vec![]])), [""]);
        let shown = lines(&json, &HashSet::new(), false);
        assert!(shown[3].hidden && shown[2].open.is_none() && shown[1].open == Some(false));
    }

    #[test]
    fn a_glance_is_short_and_keeps_what_is_private() {
        let json =
            read(r#"{"a":[1],"token":"abc","long":"0123456789012345678901234567"}"#).unwrap();
        let glance = glance(&json, false);
        assert_eq!(
            glance,
            "{a: […], token: ••••••, long: \"012345678901234567890123…\"}"
        );
        let many = read(&format!("[{}1]", "1,".repeat(500))).unwrap();
        assert!(super::glance(&many, true).chars().count() < 110);
    }
}
