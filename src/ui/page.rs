//! The page of plugins.
use super::{
    boxes::{AnyElement, Div, card, column, element, painted, push, push_any, push_child, styled},
    buttons::{button, holding, icon_button, plain, switch},
    filters::{Filter, Sort, controls, enabled, filters, sorts},
    handlers::{ACTION_PRESS, listen},
    kit,
    strings::keep,
    symbols::{AnyFn, SYMBOLS},
    wording::{text, words},
};
use crate::{
    api::{App, messages, modal},
    engine::find::ui::Ui as Symbols,
    plugins::{
        PLUGINS, Plugin,
        status::{self, Status},
    },
    style::{ALIGN_CENTER, Style},
};
use std::{cell::Cell, ffi::c_void, rc::Rc};

thread_local! {
    /// The view the plugins page was last drawn in.
    pub(super) static PAGE: Cell<Option<(u32, u32)>> = const { Cell::new(None) };
    pub(super) static FILTER: Cell<Filter> = const { Cell::new(Filter::All) };
    pub(super) static SORT: Cell<Sort> = const { Cell::new(Sort::Name) };
}

/// Draws our page again, and what is open over it.
///
/// # Safety
/// `app` is the live app GPUI hands a listener.
pub unsafe fn redraw(app: *mut c_void) {
    unsafe {
        messages::redraw(PAGE.get(), app);
        modal::redraw(app);
    }
}

/// A plugin's name and who made it beside its switch, over its description.
pub(super) fn plugin_card(symbols: &Symbols, style: &Style, plugin: &Plugin) -> Div {
    // One that is broken on this version stays off, whatever its switch said before.
    let off = crate::broken::why_off(plugin);
    let controls = controls(plugin).filter(|_| off.is_none());
    let on = off.is_none() && enabled(plugin);
    let mut control = switch(symbols, style, plugin.name, on, controls.is_none());
    if let Some(controls) = controls {
        let flip = Rc::new(move |app: &App| {
            (controls.switch)();
            app.redraw_messages();
        });
        let at = kit::action(&format!("switch-{}", plugin.name), flip);
        control = listen(symbols, control, at + 1, &ACTION_PRESS);
    }
    let title = styled(style, column(symbols), |pen| pen.share());
    // How much there is to write tells how big a plugin is.
    let credit = plugin.credit();
    let about = match (plugin.start, plugin.lines) {
        _ if off.is_some() => keep(&format!(
            "Off, as it is broken on this version of Discord: {}",
            off.unwrap_or_default()
        )),
        (Some(_), _) => credit,
        (None, Some(lines)) => keep(&format!("{credit}. {lines} lines in Vencord")),
        (None, None) => keep(&format!("{credit}. Size not known")),
    };
    let title = push(symbols, title, text(symbols, plugin.name, about));
    // The gear's button is larger than its icon, which leaves 16 pixels between that
    // and the switch.
    let mut header = styled(style, element(symbols), |pen| {
        pen.gap(0.75);
        pen.align_items(ALIGN_CENTER);
    });
    header = push(symbols, header, title);
    let open_settings: Option<kit::Run> = controls.and_then(|controls| {
        if let Some(open) = controls.settings {
            Some(Rc::new(open) as kit::Run)
        } else if plugin.page.is_some() {
            let name = plugin.name;
            Some(Rc::new(move |app: &App| kit::open(name, app)) as kit::Run)
        } else {
            None
        }
    });
    if let Some(open) = open_settings
        && modal::ready()
    {
        let id = keep(&format!("waveycord-settings-{}", plugin.name));
        let handler = kit::handler(kit::action(id, open));
        let gear = icon_button(id, "Settings", "Settings", handler)
            .and_then(|gear| {
                let looks = symbols.controls.as_ref()?.looks.as_ref()?;
                Some(plain(looks, gear))
            })
            .or_else(|| button(id, "Settings", handler));
        if let Some(gear) = gear.and_then(|gear| holding(symbols, style, gear)) {
            header = push(symbols, header, gear);
        }
    }
    header = push(symbols, header, control);
    let card = styled(style, card(symbols, style), |pen| pen.share());
    let card = push(symbols, card, header);
    push(symbols, card, words(symbols, false, plugin.description))
}

/// The plugins that are `required` or not and found by `search`, two to a row.
pub(super) fn grid(symbols: &Symbols, style: &Style, required: bool, search: &str) -> Div {
    let mut found = PLUGINS
        .iter()
        .filter(|plugin| {
            plugin.required == required
                && FILTER.get().shows(plugin, enabled(plugin))
                && plugin.found_by(search)
        })
        .collect::<Vec<_>>();
    SORT.get().order(&mut found);
    if found.is_empty() {
        return words(symbols, false, "No plugins meet the search criteria.");
    }
    let mut grid = styled(style, column(symbols), |pen| pen.gap(1.0));
    for pair in found.chunks(2) {
        let mut row = styled(style, element(symbols), |pen| pen.gap(1.0));
        for plugin in pair {
            row = push(symbols, row, plugin_card(symbols, style, plugin));
        }
        if pair.len() == 1 {
            let spacer = styled(style, element(symbols), |pen| pen.share());
            row = push(symbols, row, spacer);
        }
        grid = push(symbols, grid, row);
    }
    grid
}

/// How many plugins there are, and which of them are how far.
pub(super) fn progress(symbols: &Symbols, style: &Style) -> Div {
    let written = |plugin: &&Plugin| plugin.start.is_some();
    let count = PLUGINS.iter().filter(written).count();
    let title = keep(&format!("{count} of {} plugins ported", PLUGINS.len()));
    let mut card = push(
        symbols,
        card(symbols, style),
        text(
            symbols,
            title,
            "Working means that someone tried it in Discord.",
        ),
    );
    for status in Status::ALL {
        let of = |plugin: &&Plugin| status::of(plugin.name) == Some(status);
        let names = PLUGINS.iter().filter(written).filter(of);
        let names = names.map(|plugin| plugin.name).collect::<Vec<_>>();
        if !names.is_empty() {
            let title = keep(&format!("{}: {}", status.label(), names.len()));
            card = push(symbols, card, text(symbols, title, keep(&names.join(", "))));
        }
    }
    card
}

/// The page: how plugins work, how far they are, a search, the plugins, then those that are
/// required.
pub(super) fn catalog(
    symbols: &Symbols,
    style: &Style,
    mut root: Div,
    window: *mut c_void,
    app: *mut c_void,
) -> Div {
    let heading = |root, title| push(symbols, root, words(symbols, true, title));
    let about = text(
        symbols,
        "Plugin Management",
        "These are Vencord's plugins, rewritten for native Discord. Those with a dimmed \
         switch are still to come.",
    );
    root = push(symbols, root, push(symbols, card(symbols, style), about));
    root = heading(root, "Progress");
    root = push(symbols, root, progress(symbols, style));
    root = heading(root, "Filters");
    let mut search = String::new();
    let mut row = styled(style, element(symbols), |pen| {
        pen.gap(1.0);
        pen.align_items(ALIGN_CENTER);
    });
    // SAFETY: the live window and app of this render.
    if let Some((mut field, typed)) = unsafe { modal::kept_field("search", "", None, window, app) }
    {
        let mut holder = styled(style, column(symbols), |pen| pen.share());
        push_child(&mut holder, &mut field);
        row = push(symbols, row, holder);
        search = typed.trim().to_lowercase();
    }
    if let Some(filters) = filters(symbols, style) {
        row = push(symbols, row, filters);
    }
    if let Some(sorts) = sorts(symbols, style) {
        row = push(symbols, row, sorts);
    }
    root = push(symbols, root, row);
    root = heading(root, "Plugins");
    root = push(symbols, root, grid(symbols, style, false, &search));
    if let Some(paint) = &symbols.paint {
        let line = styled(style, element(symbols), |pen| pen.outline(false));
        root = push(symbols, root, painted(paint.border, line, paint.outline));
    }
    root = heading(root, "Required Plugins");
    push(symbols, root, grid(symbols, style, true, &search))
}

/// Draws our page into `out`, with Discord's own page, `native`, below it.
///
/// # Safety
/// All are those of a live render, on its thread.
pub unsafe fn render(
    out: *mut c_void,
    native: *mut AnyElement,
    window: *mut c_void,
    app: *mut c_void,
) {
    PAGE.set(unsafe { messages::current_view(window.cast()) });
    let symbols = SYMBOLS.wait();
    let mut root = column(symbols);
    if let Some(style) = &symbols.style {
        root = styled(style, root, |pen| pen.gap(1.0));
        root = catalog(symbols, style, root, window, app);
    } else {
        for plugin in PLUGINS.iter() {
            root = push(symbols, root, text(symbols, plugin.name, plugin.credit()));
        }
    }
    root = push(
        symbols,
        root,
        text(
            symbols,
            "Phoenix developer settings",
            "Discord's own page, which this one takes the place of.",
        ),
    );
    unsafe {
        push_any(symbols, &mut root, native);
        crate::engine::patch::fn_at::<AnyFn>(symbols.div_into_any)(out, &mut root);
    }
}
