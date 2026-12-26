//! The window with all that a message has said, which a click on "(edited)" opens.
use super::{
    log::log,
    settings::SETTINGS,
    time::{seconds, short},
};
use crate::{
    api::App,
    ui::kit::{self, Choice, Page, Sheet},
};
use std::{cell::Cell, rc::Rc};

thread_local! {
    /// Which of the texts shows.
    static CHOSEN: Cell<usize> = const { Cell::new(0) };
}

pub(super) fn wanted() -> bool {
    SETTINGS.get().enabled
}

pub(super) fn open(message: u64, app: &App) {
    let Some(states) = log().history(message) else {
        return;
    };
    CHOSEN.set(states.len() - 1);
    let sheet = Sheet {
        name: "message-history",
        title: "Message Edit History",
        about: "",
        draw: Rc::new(move |page| draw(page, message)),
    };
    kit::show(sheet, app);
}

fn draw(page: &mut Page, message: u64) {
    let (states, sent) = {
        let log = log();
        let sent = log.seen.get(&message).map(|it| it["timestamp"].clone());
        (log.history(message).unwrap_or_default(), sent)
    };
    let sent = sent.as_ref().and_then(|sent| sent.as_str());
    let when = |at: &str| short(at).unwrap_or_else(|| at.to_owned());
    if let (Some(sent), Some(first)) = (sent, states.first())
        && seconds(sent) != seconds(&first.at)
    {
        page.line(&format!(
            "{}: This edit state was not logged so it can't be displayed.",
            when(sent)
        ));
    }
    let chosen = CHOSEN.get().min(states.len().saturating_sub(1));
    let tabs = states.iter().enumerate().map(|(at, state)| {
        let name = format!("tab-{at}");
        Choice::new(&name, &when(&state.at), at == chosen, move |_| {
            CHOSEN.set(at)
        })
    });
    page.buttons(tabs.collect());
    if let Some(state) = states.get(chosen) {
        page.text(&state.content);
    }
}
