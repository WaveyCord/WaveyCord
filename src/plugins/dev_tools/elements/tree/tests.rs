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

#[test]
fn list_items_are_clipped_to_their_list_viewport() {
    let json = r#"{"root": "w", "nodes": {
        "w": {"accesskit_id": "1", "children": ["h", "l"], "aria": {"role": "Window"}},
        "h": {"accesskit_id": "2", "aria": {"role": "Button", "label": "Header"}},
        "l": {"accesskit_id": "3", "children": ["i", "o"], "aria": {"role": "List"}},
        "i": {"accesskit_id": "4", "aria": {"role": "ListItem", "label": "Row"}},
        "o": {"accesskit_id": "5", "aria": {"role": "ListItem", "label": "Offscreen"}}}}"#;
    let tree = Tree::read(json.as_bytes()).unwrap();
    let bounds = HashMap::from([
        (1, [0.0, 0.0, 400.0, 400.0]),
        (2, [0.0, 0.0, 400.0, 45.0]),
        (3, [0.0, 45.0, 400.0, 355.0]),
        (4, [0.0, 27.0, 400.0, 59.0]),
        (5, [0.0, -40.0, 400.0, 30.0]),
    ]);
    // Clipped to list top (45.0): height shrinks from 59 to 41.
    assert_eq!(tree.clipped("4", &bounds), Some([0.0, 45.0, 400.0, 41.0]));
    assert_eq!(tree.clipped("5", &bounds), None);
    // Point over header hits header, not the scrolled list item behind it.
    assert_eq!(tree.at([20.0, 30.0], &bounds).as_deref(), Some("2"));
    // Point inside the visible part of the list item hits the item.
    assert_eq!(tree.at([20.0, 60.0], &bounds).as_deref(), Some("4"));
}
