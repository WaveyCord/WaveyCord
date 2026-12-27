//! The elements, from what GPUI writes of them for those who debug screen readers.
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Tree {
    roots: Vec<String>,
    elements: HashMap<String, Element>,
}

struct Element {
    role: String,
    label: String,
    /// All else that is known of it.
    more: Vec<(String, String)>,
    children: Vec<String>,
}

/// An element as it shows.
pub(super) struct Line {
    pub(super) id: String,
    pub(super) depth: usize,
    /// Whether it is open, if there is anything in it.
    pub(super) open: Option<bool>,
    pub(super) text: String,
}

impl Element {
    /// Like a tag of HTML, with its label.
    fn text(&self) -> String {
        const MOST: usize = 80;
        if self.label.is_empty() {
            return format!("<{}>", self.role);
        }
        let label = self.label.replace('\n', " ");
        let short = label.chars().take(MOST).collect::<String>();
        let rest = if short.len() < label.len() { "…" } else { "" };
        format!("<{}> {short}{rest}", self.role)
    }
}

impl Tree {
    pub(super) fn read(written: &[u8]) -> Option<Self> {
        let written = serde_json::from_slice::<Value>(written).ok()?;
        let nodes = written["nodes"].as_object()?;
        // Its short names are given out anew each time.
        let id = |name: &str| Some(nodes.get(name)?["accesskit_id"].as_str()?.to_owned());
        let elements = nodes.values().filter_map(|node| {
            let aria = node["aria"].as_object()?;
            let text = |key: &str| aria.get(key).and_then(Value::as_str).unwrap_or_default();
            let children = node["children"].as_array().into_iter().flatten();
            let children = children.filter_map(|child| id(child.as_str()?));
            let (role, label) = (text("role").to_owned(), text("label").to_owned());
            let more = aria
                .iter()
                .filter(|(key, _)| !["role", "label"].contains(&key.as_str()))
                .map(|(key, value)| (key.replace('_', " "), plain(value)));
            let element = Element {
                role,
                more: more.collect(),
                children: children.collect(),
                label,
            };
            Some((node["accesskit_id"].as_str()?.to_owned(), element))
        });
        let elements = elements.collect::<HashMap<_, _>>();
        let root = written["root"].as_str().and_then(id);
        let roots = root.map_or_else(
            || {
                let within = elements.values().flat_map(|element| &element.children);
                let within = within.collect::<HashSet<_>>();
                let mut roots = elements
                    .keys()
                    .filter(|id| !within.contains(id))
                    .cloned()
                    .collect::<Vec<_>>();
                roots.sort_unstable();
                roots
            },
            |root| vec![root],
        );
        Some(Self { roots, elements })
    }

    pub(super) fn count(&self) -> usize {
        self.elements.len()
    }

    /// Those in open ones. The first few levels are open, and so are those with just one
    /// in them; the ones in `turned` are the other way around.
    pub(super) fn lines(&self, turned: &HashSet<String>) -> Vec<Line> {
        const OPEN: usize = 3;
        let mut lines = Vec::new();
        let mut seen = HashSet::new();
        let mut left = self
            .roots
            .iter()
            .rev()
            .map(|id| (id, 0))
            .collect::<Vec<_>>();
        while let Some((id, depth)) = left.pop() {
            let Some(element) = self.elements.get(id).filter(|_| seen.insert(id)) else {
                continue;
            };
            let count = element.children.len();
            let usual = depth < OPEN || count == 1;
            let open = (count > 0).then(|| usual != turned.contains(id));
            if open == Some(true) {
                left.extend(element.children.iter().rev().map(|id| (id, depth + 1)));
            }
            lines.push(Line {
                id: id.clone(),
                depth,
                open,
                text: element.text(),
            });
        }
        lines
    }

    /// Those with `search` in their role or label, in the order they are in.
    pub(super) fn matching(&self, search: &str) -> Vec<Line> {
        let search = search.to_lowercase();
        let mut lines = Vec::new();
        let mut seen = HashSet::new();
        let mut left = self.roots.iter().rev().collect::<Vec<_>>();
        while let Some(id) = left.pop() {
            let Some(element) = self.elements.get(id).filter(|_| seen.insert(id)) else {
                continue;
            };
            left.extend(element.children.iter().rev());
            let text = element.text();
            if text.to_lowercase().contains(&search) {
                lines.push(Line {
                    id: id.clone(),
                    depth: 0,
                    open: None,
                    text,
                });
            }
        }
        lines
    }

    /// An element as it shows, and all else that is known of it.
    pub(super) fn details(&self, id: &str) -> Option<(String, Vec<String>)> {
        let element = self.elements.get(id)?;
        let more = element.more.iter();
        let mut details = more
            .map(|(key, value)| format!("{key}: {value}"))
            .collect::<Vec<_>>();
        details.push(format!("children: {}", element.children.len()));
        Some((element.text(), details))
    }
}

/// A value without the marks of JSON.
fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(values) => values.iter().map(plain).collect::<Vec<_>>().join(", "),
        value => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WRITTEN: &str = r#"{"root": "a", "nodes": {
        "a": {"accesskit_id": "1", "children": ["b", "c"], "aria": {"role": "Window"}},
        "b": {"accesskit_id": "2", "aria": {"role": "Button", "label": "Send",
            "on_action": ["Click", "Focus"]}},
        "c": {"accesskit_id": "3", "children": ["a"], "aria": {"role": "List"}}}}"#;

    fn texts(lines: &[Line]) -> Vec<String> {
        let texts = lines
            .iter()
            .map(|line| format!("{}{}", line.depth, line.text));
        texts.collect()
    }

    #[test]
    fn elements_go_in_order_and_each_once() {
        let tree = Tree::read(WRITTEN.as_bytes()).unwrap();
        let mut turned = HashSet::new();
        let all = ["0<Window>", "1<Button> Send", "1<List>"];
        assert_eq!(texts(&tree.lines(&turned)), all);
        turned.insert("1".into());
        assert_eq!(texts(&tree.lines(&turned)), all[..1]);
        assert_eq!(texts(&tree.matching("send")), ["0<Button> Send"]);
        let (element, details) = tree.details("2").unwrap();
        assert_eq!(element, "<Button> Send");
        assert!(
            details.contains(&"on action: Click, Focus".to_owned()),
            "{details:?}"
        );
    }
}
