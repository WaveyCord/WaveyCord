//! The page of elements: tools above, the tree beside what is known of the selected one, and
//! the way to that below.
use super::{
    STATE, again, highlight, mark,
    panes::{scrolling, text},
    pick, press, select,
    tree::Line,
};
use crate::{
    plugins::dev_tools::{
        find::{CODE, SMALL, SMALL_BOLD},
        requests::clipped,
    },
    style::{ALIGN_CENTER, Pen},
    ui::{
        self, Div,
        kit::{self, Page},
    },
};

use std::cell::Cell;

/// Of what stands for code, on dark and on light alike.
const TAG: u32 = 0x5a9c_f8ff;
const NAME: u32 = 0x4db6_c9ff;
const VALUE: u32 = 0xe58a_4fff;
const QUIET: u32 = 0x8f8f_8fff;
const LINE: u32 = 0x8080_803d;
const SELECTED: u32 = 0x5a9c_f840;
const HEADER: u32 = 0x8080_8012;
const CONTENT: u32 = 0x5a9c_f866;

/// In rems: of a line of the tree, and of the bars around it.
const HEIGHT: f32 = 1.125;
const BAR: f32 = 1.75;
const STEP: f32 = 0.75;
/// Of the page, as one of Discord's lengths.
const SIDE: u64 = 0x3EB3_3333_0000_0002;

/// In pixels before the zoom: what is above and below the page, and how high it is at least.
const AROUND: f32 = 135.0;
const LEAST: f32 = 200.0;

/// Far more than fit, and few enough to draw at once.
const MOST: usize = 300;

thread_local! {
    /// Whether it is an arrow that is being pressed, not the rest of its line.
    static ARROW: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn draw(page: &mut Page) {
    match whole(page) {
        Some(all) => page.whole(all),
        None => page.line("This version of Discord has no room for the elements."),
    }
}

fn whole(page: &mut Page) -> Option<Div> {
    let mut all = ui::full_column()?;
    let (window, app) = page.around();
    // The page is in one that scrolls as a whole, so it has no height of its own.
    // SAFETY: the live window, and what is ours until it is given away.
    unsafe {
        let height = highlight::height(window.cast())? - AROUND * ui::zoom();
        ui::restyle(&raw mut all, |pen| {
            pen.tall_pixels(height.max(LEAST));
        });
    }
    let mut middle = ui::row(|pen| {
        pen.full_width();
        pen.share();
        pen.least_height(0.0);
    })?;
    let tree = tree(page)?;
    let mut left = ui::row(|pen| {
        pen.share();
        pen.least_height(0.0);
    })?;
    let mut right = ui::row(|pen| {
        pen.width(SIDE);
        pen.no_shrink();
        pen.least_height(0.0);
        pen.outline_left();
        pen.border_color(LINE);
    })?;
    // SAFETY: the page's own window and app.
    unsafe {
        left = scrolling(0, clipped(left), tree, window, app)?;
        right = scrolling(1, clipped(right), side()?, window, app)?;
    }
    middle = join(middle, left);
    middle = join(middle, right);
    all = join(all, tools(page)?);
    all = join(all, middle);
    Some(join(all, way()?))
}

fn join(mut parent: Div, child: Div) -> Div {
    let mut out = Div::room();
    // SAFETY: both are ours, and given away.
    unsafe { ui::add(&raw mut out, &raw mut parent, child) };
    out
}

fn filled(parent: Div, texts: impl IntoIterator<Item = Option<Div>>) -> Div {
    texts.into_iter().flatten().fold(parent, join)
}

fn bar(write: impl FnOnce(&Pen)) -> Option<Div> {
    ui::row(|pen| {
        pen.full_width();
        pen.no_shrink();
        pen.align_items(ALIGN_CENTER);
        pen.border_color(LINE);
        write(pen);
    })
}

fn tools(page: &mut Page) -> Option<Div> {
    let mut tools = bar(|pen| {
        pen.gap(0.25);
        pen.padding(0.25);
        pen.outline_bottom();
    })?;
    if let Some(picking) = pick::picking() {
        let button = page.tool(
            "pick",
            "ExperimentalDirectSelect",
            "Pick an element",
            picking,
            |app| {
                pick::turn(app);
                again(app);
            },
        );
        tools = filled(tools, [button]);
    }
    let refresh = page.tool("refresh", "Refresh", "Refresh", false, |app| {
        mark(app);
        again(app);
    });
    tools = filled(tools, [refresh]);
    let search = STATE.with_borrow(|state| state.search.clone());
    let field = page.search("search", &search, Some("Find by role or label"), |typed| {
        STATE.with_borrow_mut(|state| {
            typed.clone_into(&mut state.search);
            state.above = 0;
        });
    });
    if let Some(mut field) = field {
        let mut room = ui::row(|pen| pen.share())?;
        ui::push_child(&mut room, &mut field);
        tools = join(tools, room);
    }
    Some(tools)
}

fn tree(page: &mut Page) -> Option<Div> {
    let (lines, chosen, above, count) = STATE.with_borrow(|state| {
        let lines = if state.search.is_empty() {
            state.tree.lines(&state.turned)
        } else {
            state.tree.matching(&state.search)
        };
        (lines, state.chosen.clone(), state.above, state.tree.count())
    });
    let mut tree = ui::full_column()?;
    // SAFETY: ours, until it is given away.
    unsafe { ui::restyle(&raw mut tree, |pen| pen.padding_top(0.25)) };
    if count == 0 {
        page.changing();
        let wait = text("Reading the elements of Discord's window…", SMALL, QUIET);
        return Some(filled(tree, [indented(0, wait)]));
    }
    let above = above.min(lines.len().saturating_sub(1));
    let below = lines.len().saturating_sub(above + MOST);
    if above > 0 {
        let note = text(&format!("▴ {above} more above"), SMALL, QUIET);
        let note = indented(0, note)?;
        tree = join(
            tree,
            kit::pressable("elements-above", note, |app| {
                STATE.with_borrow_mut(|state| state.above = 0);
                again(app);
            }),
        );
    }
    for line in lines.into_iter().skip(above).take(MOST) {
        let chosen = chosen.as_ref() == Some(&line.id);
        tree = filled(tree, [branch(line, chosen)]);
    }
    if below > 0 {
        let note = format!("▾ {below} more below: close some, or search");
        tree = filled(tree, [indented(0, text(&note, SMALL, QUIET))]);
    }
    Some(tree)
}

fn indented(depth: usize, inside: Option<Div>) -> Option<Div> {
    let row = ui::row(|pen| {
        pen.full_width();
        pen.tall(HEIGHT);
        pen.no_shrink();
        pen.align_items(ALIGN_CENTER);
        pen.padding_left(0.5 + STEP * depth as f32);
    })?;
    Some(filled(row, [inside]))
}

/// An element like a tag, which selects it when pressed, and what opens or closes it.
fn branch(line: Line, chosen: bool) -> Option<Div> {
    let Line {
        id,
        depth,
        open,
        role,
        label,
    } = line;
    let mut row = indented(depth, None)?;
    if chosen {
        // SAFETY: ours, until it is given away.
        unsafe { ui::restyle(&raw mut row, |pen| pen.background(SELECTED)) };
    }
    let mut arrow = ui::row(|pen| {
        pen.square_rems(0.875);
        pen.no_shrink();
    })?;
    if let Some(open) = open {
        let icon = if open {
            "ChevronSmallDown"
        } else {
            "ChevronSmallRight"
        };
        if let Some(mut icon) = kit::small_icon(icon, 12.0, QUIET) {
            ui::push_child(&mut arrow, &mut icon);
        }
        let id = id.clone();
        let name = format!("elements-arrow-{id}");
        arrow = kit::pressable(&name, arrow, move |app| {
            ARROW.set(true);
            press(&id, app);
        });
    }
    row = join(row, arrow);

    let mut tag = ui::row(|pen| pen.no_shrink())?;
    let shut = open == Some(false);
    tag = filled(tag, [text("<", CODE, QUIET), text(&role, CODE, TAG)]);
    if !label.is_empty() {
        tag = filled(
            tag,
            [
                text("\u{a0}label", CODE, NAME),
                text("=\"", CODE, QUIET),
                text(&label, CODE, VALUE),
                text("\"", CODE, QUIET),
            ],
        );
    }
    let end = match open {
        None => "/>",
        Some(_) => ">",
    };
    tag = filled(tag, [text(end, CODE, QUIET)]);
    if shut {
        tag = filled(tag, [text("…", CODE, QUIET)]);
    }
    let name = format!("elements-tag-{id}");
    Some(kit::pressable(&name, join(row, tag), move |app| {
        // The arrow hears of a press before the line that it is on.
        if !ARROW.take() {
            select(&id, app);
        }
    }))
}

/// What is known of the selected element.
fn side() -> Option<Div> {
    let column = ui::full_column()?;
    let known = STATE.with_borrow(|state| {
        let id = state.chosen.as_ref()?;
        Some((state.tree.properties(id)?, state.bounds))
    });
    let Some((properties, bounds)) = known else {
        let hint = text("Select an element to see more of it", SMALL, QUIET);
        return Some(filled(column, [indented(0, hint)]));
    };
    let mut column = filled(column, [title("Properties")]);
    for (name, value) in properties {
        let row = ui::row(|pen| {
            pen.full_width();
            pen.padding_left(0.75);
            pen.padding_top(0.125);
        })?;
        let row = filled(
            row,
            [
                text(&name, CODE, NAME),
                text(":\u{a0}", CODE, QUIET),
                ui::written(CODE, &format!("{value};")),
            ],
        );
        column = join(column, row);
    }
    if let Some([x, y, width, height]) = bounds {
        column = filled(column, [spacer(), title("Box")]);
        let size = ui::written(SMALL, &format!("{width:.0} × {height:.0}"));
        let content = ui::row(|pen| {
            pen.background(CONTENT);
            pen.padding(0.75);
            pen.padding_left(2.0);
            pen.padding_right(2.0);
        })?;
        let frame = ui::row(|pen| {
            pen.full_width();
            pen.padding(0.75);
        })?;
        column = join(column, join(frame, filled(content, [size])));
        let place = text(&format!("at {x:.0}, {y:.0}"), SMALL, QUIET);
        column = filled(column, [indented(0, place)]);
    }
    Some(column)
}

fn spacer() -> Option<Div> {
    ui::row(|pen| pen.tall(0.5))
}

fn title(name: &str) -> Option<Div> {
    let bar = bar(|pen| {
        pen.tall(1.5);
        pen.padding_left(0.5);
        pen.background(HEADER);
        pen.outline_bottom();
    })?;
    Some(filled(bar, [ui::written(SMALL_BOLD, name)]))
}

/// The elements around the selected one, from the outermost on.
fn way() -> Option<Div> {
    let mut way = bar(|pen| {
        pen.tall(BAR);
        pen.padding_left(0.5);
        pen.gap(0.5);
        pen.outline(false);
    })?;
    let path = STATE.with_borrow(|state| {
        let id = state.chosen.as_ref()?;
        Some(state.tree.path(id))
    });
    let path = path.unwrap_or_default();
    let last = path.len().saturating_sub(1);
    for (at, (id, role)) in path.into_iter().enumerate() {
        let color = if at == last { TAG } else { QUIET };
        let Some(step) = text(&role, SMALL, color) else {
            continue;
        };
        let name = format!("elements-way-{at}");
        way = join(
            way,
            kit::pressable(&name, step, move |app| select(&id, app)),
        );
    }
    Some(way)
}
