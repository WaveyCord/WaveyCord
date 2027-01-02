//! The plugin's settings page.
use super::{clear_active, settings::SETTINGS};
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "persist-state",
        "Persist State",
        "Whether to persist the state of the silent message toggle when changing channels",
        now.persist_state,
        |_| {
            let mut reset = false;
            SETTINGS.change(|settings| {
                settings.persist_state = !settings.persist_state;
                reset = !settings.persist_state;
            });
            if reset {
                clear_active();
            }
        },
    );
    page.toggle(
        "auto-disable",
        "Auto Disable",
        "Automatically disable the silent message toggle again after sending one",
        now.auto_disable,
        |_| SETTINGS.change(|settings| settings.auto_disable = !settings.auto_disable),
    );
}
