//! The plugin's settings page.
use super::settings::{SETTINGS, shows};
use crate::{api::decorations, ui::kit::Page};

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "messages",
        "Messages",
        "Show indicators inside messages",
        now.messages,
        |app| {
            SETTINGS.change(|settings| settings.messages = !settings.messages);
            decorations::everywhere(shows());
            app.redraw_messages();
        },
    );
}
