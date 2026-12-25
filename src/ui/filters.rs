//! Which plugins the page shows.
use super::{
    boxes::{Div, column, push_any, styled},
    kit,
    page::FILTER,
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
    plugin.controls.filter(|controls| (controls.ready)())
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
}

impl Filter {
    pub(crate) const ALL: [Self; 4] = [Self::All, Self::Enabled, Self::Disabled, Self::Available];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "Show All",
            Self::Enabled => "Show Enabled",
            Self::Disabled => "Show Disabled",
            Self::Available => "Show Available",
        }
    }

    pub(crate) fn shows(self, plugin: &Plugin, enabled: bool) -> bool {
        match self {
            Self::All => true,
            Self::Enabled => enabled,
            Self::Disabled => !enabled,
            Self::Available => plugin.start.is_some(),
        }
    }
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
    let mut select = kit::select("waveycord-filter", &options, chosen, Rc::new(choose))?;
    let mut holder = styled(style, column(symbols), |pen| pen.share());
    // SAFETY: a live element, moved into a live box.
    unsafe { push_any(symbols, &mut holder, &raw mut select) };
    Some(holder)
}
