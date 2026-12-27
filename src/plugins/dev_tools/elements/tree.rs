//! The elements, from what GPUI writes of them for those who debug screen readers.
use super::highlight::Bounds;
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
    pub(super) role: String,
    pub(super) label: String,
}

impl Element {
    /// Whether it is open before it was ever turned, `depth` deep.
    fn usual(&self, depth: usize) -> bool {
        const OPEN: usize = 3;
        depth < OPEN || self.children.len() == 1
    }

    /// Its label, on one line and not too long.
    fn short(&self) -> String {
        const MOST: usize = 80;
        let label = self.label.replace('\n', " ");
        let short = label.chars().take(MOST).collect::<String>();
        let rest = if short.len() < label.len() { "…" } else { "" };
        short + rest
    }

    /// Like a tag of HTML, with its label.
    fn text(&self) -> String {
        if self.label.is_empty() {
            return format!("<{}>", self.role);
        }
        format!("<{}> {}", self.role, self.short())
    }

    fn line(&self, id: &str, depth: usize, open: Option<bool>) -> Line {
        Line {
            id: id.to_owned(),
            depth,
            open,
            role: self.role.clone(),
            label: self.short(),
        }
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
            let open = (count > 0).then(|| element.usual(depth) != turned.contains(id));
            if open == Some(true) {
                left.extend(element.children.iter().rev().map(|id| (id, depth + 1)));
            }
            lines.push(element.line(id, depth, open));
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
                lines.push(element.line(id, 0, None));
            }
        }
        lines
    }

    /// The innermost element at a point, of those on top. What is in an element is no larger
    /// to the eye than that, and later ones are over earlier ones.
    pub(super) fn at(&self, at: [f32; 2], bounds: &HashMap<u64, Bounds>) -> Option<String> {
        let mut seen = HashSet::new();
        let mut roots = self.roots.iter().rev();
        roots.find_map(|root| self.hit(root, at, bounds, &mut seen))
    }

    fn hit<'a>(
        &'a self,
        id: &'a str,
        at: [f32; 2],
        bounds: &HashMap<u64, Bounds>,
        seen: &mut HashSet<&'a str>,
    ) -> Option<String> {
        let element = self.elements.get(id).filter(|_| seen.insert(id))?;
        let own = id.parse().ok().and_then(|id| bounds.get(&id));
        let within = own.map(|&[x, y, width, height]| {
            (x..x + width).contains(&at[0]) && (y..y + height).contains(&at[1])
        });
        if within == Some(false) {
            return None;
        }
        let mut inner = element.children.iter().rev();
        let inner = inner.find_map(|child| self.hit(child, at, bounds, seen));
        // An empty one that says nothing is likely to be over something that does.
        let says = !element.children.is_empty() || !element.label.is_empty();
        inner.or_else(|| (within == Some(true) && says).then(|| id.to_owned()))
    }

    /// What to turn for just those around `id` to be open.
    pub(super) fn reveal(&self, id: &str) -> HashSet<String> {
        let around = self.parents();
        let mut path = HashSet::new();
        let mut inner = id;
        while let Some(&parent) = around.get(inner).filter(|parent| path.insert(**parent)) {
            inner = parent;
        }
        let mut turned = HashSet::new();
        let mut seen = HashSet::new();
        let mut left = self.roots.iter().map(|root| (root, 0)).collect::<Vec<_>>();
        while let Some((id, depth)) = left.pop() {
            let Some(element) = self.elements.get(id).filter(|_| seen.insert(id)) else {
                continue;
            };
            let open = path.contains(id.as_str());
            if element.usual(depth) != open {
                turned.insert(id.clone());
            }
            left.extend(element.children.iter().map(|child| (child, depth + 1)));
        }
        turned
    }

    /// An element as it shows.
    pub(super) fn text(&self, id: &str) -> Option<String> {
        Some(self.elements.get(id)?.text())
    }

    /// All that is known of an element, by name.
    pub(super) fn properties(&self, id: &str) -> Option<Vec<(String, String)>> {
        let element = self.elements.get(id)?;
        let mut properties = vec![("role".to_owned(), element.role.clone())];
        if !element.label.is_empty() {
            properties.push(("label".to_owned(), format!("\"{}\"", element.short())));
        }
        properties.extend(element.more.iter().cloned());
        properties.push(("children".to_owned(), element.children.len().to_string()));
        Some(properties)
    }

    /// The ids and roles of the elements around `id`, from the outermost on, and its own.
    pub(super) fn path(&self, id: &str) -> Vec<(String, String)> {
        let around = self.parents();
        let mut path = Vec::<(String, String)>::new();
        let mut inner = Some(id);
        while let Some(id) = inner
            && let Some(element) = self.elements.get(id)
            && path.iter().all(|(known, _)| known != id)
        {
            path.push((id.to_owned(), element.role.clone()));
            // Nothing is around the outermost, whatever says to have it in it.
            let outermost = self.roots.iter().any(|root| root == id);
            inner = around.get(id).copied().filter(|_| !outermost);
        }
        path.reverse();
        path
    }

    fn parents(&self) -> HashMap<&str, &str> {
        let elements = self.elements.iter();
        let children = elements.flat_map(|(parent, element)| {
            let children = element.children.iter();
            children.map(move |child| (child.as_str(), parent.as_str()))
        });
        children.collect()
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
            .map(|line| format!("{}<{}> {}", line.depth, line.role, line.label));
        texts.collect()
    }

    #[test]
    fn elements_go_in_order_and_each_once() {
        let tree = Tree::read(WRITTEN.as_bytes()).unwrap();
        let mut turned = HashSet::new();
        let all = ["0<Window> ", "1<Button> Send", "1<List> "];
        assert_eq!(texts(&tree.lines(&turned)), all);
        turned.insert("1".into());
        assert_eq!(texts(&tree.lines(&turned)), all[..1]);
        assert_eq!(texts(&tree.matching("send")), ["0<Button> Send"]);
        assert_eq!(tree.text("2").as_deref(), Some("<Button> Send"));
        let properties = tree.properties("2").unwrap();
        let action = ("on action".to_owned(), "Click, Focus".to_owned());
        assert!(properties.contains(&action), "{properties:?}");
        let path = tree.path("2").into_iter().map(|step| step.1);
        assert_eq!(path.collect::<Vec<_>>(), ["Window", "Button"]);
    }

    #[test]
    fn a_point_is_in_the_innermost_element() {
        let tree = Tree::read(WRITTEN.as_bytes()).unwrap();
        let bounds = [(1, [0.0, 0.0, 100.0, 100.0]), (2, [10.0, 10.0, 20.0, 20.0])];
        let bounds = HashMap::from(bounds);
        assert_eq!(tree.at([15.0, 15.0], &bounds).as_deref(), Some("2"));
        assert_eq!(tree.at([50.0, 50.0], &bounds).as_deref(), Some("1"));
        assert_eq!(tree.at([500.0, 5.0], &bounds), None);
        assert_eq!(texts(&tree.lines(&tree.reveal("2"))).len(), 3);
    }
}
