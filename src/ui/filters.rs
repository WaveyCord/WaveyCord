//! Which plugins the page shows.
use super::{
    boxes::{AnyElement, Div, column, push_any, styled},
    kit,
    page::{FILTER, SORT},
};
use crate::{
    api::App,
    engine::find::ui::Ui as Symbols,
    plugins::{self, Plugin},
    style::Style,
};
use std::rc::Rc;

/// How the page turns `plugin` on and off, once it can.
pub(super) fn controls(plugin: &Plugin) -> Option<&'static plugins::Controls> {
    plugin.controls.filter(|controls| {
        controls
            .ready
            .map_or_else(|| plugins::registry::is_ready(plugin.name), |ready| ready())
    })
}

pub(super) fn enabled(plugin: &Plugin) -> bool {
    plugin.required || controls(plugin).is_some_and(|controls| (controls.enabled)())
}

/// Which plugins the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Filter {
    All,
    Enabled,
    Disabled,
    /// Those that are more than a definition.
    Available,
    /// Those still to be written.
    Unavailable,
}

impl Filter {
    pub(crate) const ALL: [Self; 5] = [
        Self::All,
        Self::Enabled,
        Self::Disabled,
        Self::Available,
        Self::Unavailable,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "Show All",
            Self::Enabled => "Show Enabled",
            Self::Disabled => "Show Disabled",
            Self::Available => "Show Available",
            Self::Unavailable => "Show Unavailable",
        }
    }

    pub(crate) fn shows(self, plugin: &Plugin, enabled: bool) -> bool {
        match self {
            Self::All => true,
            Self::Enabled => enabled,
            Self::Disabled => !enabled,
            Self::Available => plugin.start.is_some(),
            Self::Unavailable => plugin.start.is_none(),
        }
    }
}

/// In which order the page shows plugins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sort {
    Name,
    /// By how much there is to write. Those that are written, or of an unknown size, are last.
    Biggest,
    Smallest,
}

impl Sort {
    pub(crate) const ALL: [Self; 3] = [Self::Name, Self::Biggest, Self::Smallest];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Name => "Sort by Name",
            Self::Biggest => "Biggest First",
            Self::Smallest => "Smallest First",
        }
    }

    /// Orders `plugins`, which are by name.
    pub(crate) fn order(self, plugins: &mut [&Plugin]) {
        let lines = |plugin: &&Plugin| plugin.lines.unwrap_or_default();
        match self {
            Self::Name => {}
            Self::Biggest => plugins.sort_by_key(|plugin| std::cmp::Reverse(lines(plugin))),
            Self::Smallest => {
                plugins.sort_by_key(|plugin| (plugin.lines.is_none(), lines(plugin)));
            }
        }
    }
}

/// A dropdown of the orders.
pub(super) fn sorts(symbols: &Symbols, style: &Style) -> Option<Div> {
    let options = Sort::ALL.map(|sort| (sort.label(), sort.label()));
    let choose = |label: &str, _: &App| {
        if let Some(sort) = Sort::ALL.into_iter().find(|known| known.label() == label) {
            SORT.set(sort);
        }
    };
    let chosen = SORT.get().label();
    let select = kit::select("waveycord-sort", &options, chosen, Rc::new(choose))?;
    Some(held(symbols, style, select))
}

/// A dropdown of the filters.
pub(super) fn filters(symbols: &Symbols, style: &Style) -> Option<Div> {
    let options = Filter::ALL.map(|filter| (filter.label(), filter.label()));
    let choose = |label: &str, _: &App| {
        if let Some(filter) = Filter::ALL.into_iter().find(|known| known.label() == label) {
            FILTER.set(filter);
        }
    };
    let chosen = FILTER.get().label();
    let select = kit::select("waveycord-filter", &options, chosen, Rc::new(choose))?;
    Some(held(symbols, style, select))
}

/// `select` in an equal share of its row.
fn held(symbols: &Symbols, style: &Style, mut select: AnyElement) -> Div {
    let mut holder = styled(style, column(symbols), |pen| pen.share());
    // SAFETY: a live element, moved into a live box.
    unsafe { push_any(symbols, &mut holder, &raw mut select) };
    holder
}
