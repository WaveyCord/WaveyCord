//! What is on the pages of the details.
use super::{
    again,
    json::{self, Json},
    secrets,
    tree::{LONG, Line, Path, glance, lines, part},
};
use crate::{
    plugins::dev_tools::{
        elements::text,
        find::{CODE, SMALL},
        originals::Key,
        parts::{NAME, QUIET, TAG, VALUE, arrow, filled, indented, join},
    },
    ui::{self, Div, kit},
};
use std::{cell::RefCell, collections::HashSet, rc::Rc, sync::Arc};

/// A body, by its request and which of both it is.
type Which = (Key, usize);

/// The body that shows, and what is open of it.
struct Shown {
    which: Which,
    json: Option<Rc<Json>>,
    turned: HashSet<Path>,
    /// How many lines are out of sight above.
    above: usize,
}

/// Few enough to draw at once.
const MOST: usize = 250;

thread_local! {
    static SHOWN: RefCell<Option<Shown>> = const { RefCell::new(None) };
}

pub(super) fn headers(headers: &[(String, String)]) -> Option<Div> {
    let mut all = ui::full_column()?;
    if headers.is_empty() {
        return Some(filled(all, [text("None", SMALL, QUIET)]));
    }
    let shown = secrets::shown();
    for (name, value) in headers {
        let mut row = ui::row(|pen| {
            pen.full_width();
            pen.gap(0.5);
            pen.padding_top(0.125);
        })?;
        let label = ui::row(|pen| {
            pen.wide(10.0);
            pen.no_shrink();
        })?;
        row = join(row, filled(label, [text(name, SMALL, QUIET)]));
        let says = if shown || !secrets::private(name) {
            ui::written(SMALL, value)
        } else {
            text(secrets::HIDDEN, SMALL, QUIET)
        };
        let room = ui::row(|pen| pen.share())?;
        all = join(all, join(row, filled(room, [says])));
    }
    Some(all)
}

pub(super) fn body(which: Which, body: &Arc<str>) -> Option<Div> {
    let (json, turned, above) = SHOWN.with_borrow_mut(|shown| {
        let shown = match shown {
            Some(shown) if shown.which == which => shown,
            _ => shown.insert(Shown {
                which,
                json: json::read(body).map(Rc::new),
                turned: HashSet::new(),
                above: 0,
            }),
        };
        (shown.json.clone(), shown.turned.clone(), shown.above)
    });
    match json {
        Some(json) => tree(&json, &turned, above),
        None => plain(body),
    }
}

/// Changes what shows of the body, and draws it again.
fn change(app: &crate::api::App, change: impl FnOnce(&mut Shown)) {
    SHOWN.with_borrow_mut(|shown| shown.as_mut().map(change));
    again(app);
}

fn plain(body: &str) -> Option<Div> {
    const LONGEST: usize = 20_000;
    let all = ui::full_column()?;
    if !secrets::shown() && secrets::mentions(body) {
        let note = "This may have something private in it. Show private values to see it.";
        return Some(filled(all, [ui::written(SMALL, note)]));
    }
    let end = body.char_indices().nth(LONGEST).map(|(at, _)| at);
    let said = ui::written(CODE, &body[..end.unwrap_or(body.len())]);
    let note = end.map(|end| format!("… and {} more bytes", body.len() - end));
    let note = note.and_then(|note| text(&note, SMALL, QUIET));
    Some(filled(all, [said, note]))
}

fn tree(json: &Json, turned: &HashSet<Path>, above: usize) -> Option<Div> {
    let shown = secrets::shown();
    let lines = lines(json, turned, shown);
    let above = above.min(lines.len().saturating_sub(1));
    let below = lines.len().saturating_sub(above + MOST);
    let mut tree = ui::full_column()?;
    if above > 0 {
        let note = indented(0, text(&format!("▴ {above} more above"), SMALL, QUIET))?;
        tree = join(
            tree,
            kit::pressable("json-above", note, |app| {
                change(app, |shown| shown.above = shown.above.saturating_sub(MOST));
            }),
        );
    }
    for line in lines.into_iter().skip(above).take(MOST) {
        tree = filled(tree, [branch(line, shown)]);
    }
    if below > 0 {
        let note = indented(0, text(&format!("▾ {below} more below"), SMALL, QUIET))?;
        tree = join(
            tree,
            kit::pressable("json-below", note, |app| {
                change(app, |shown| shown.above += MOST);
            }),
        );
    }
    Some(tree)
}

fn branch(line: Line, all: bool) -> Option<Div> {
    let mut row = join(indented(line.path.len(), None)?, arrow(line.open)?);
    if let Some(name) = &line.name {
        row = filled(row, [text(name, CODE, NAME), text(":\u{a0}", CODE, QUIET)]);
    }
    let long = matches!(line.value, Json::Text(_)) && line.open == Some(true);
    let says = match line.value {
        _ if line.hidden => text(secrets::HIDDEN, CODE, QUIET),
        Json::Plain(text_) => text(text_, CODE, TAG),
        Json::Text(_) if long => None,
        Json::Text(said) => text(&format!("\"{}\"", part(said, LONG)), CODE, VALUE),
        other => text(&glance(other, all), CODE, QUIET),
    };
    row = filled(row, [says]);
    if line.open.is_some() {
        let path = line.path.clone();
        let name = format!("json-{path:?}");
        row = kit::pressable(&name, row, move |app| {
            change(app, |shown| {
                if !shown.turned.remove(&path) {
                    shown.turned.insert(path.clone());
                }
            });
        });
    }
    let Json::Text(said) = line.value else {
        return Some(row);
    };
    if !long {
        return Some(row);
    }
    // All of it, on as many lines as it takes.
    let below = ui::row(|pen| {
        pen.full_width();
        pen.padding_left(1.375 + 0.75 * line.path.len() as f32);
    })?;
    let both = join(ui::full_column()?, row);
    Some(join(both, filled(below, [ui::written(CODE, said)])))
}
