//! The plugin's settings page.
use super::settings::{SETTINGS, shows};
use crate::{api::decorations, ui::kit::Page};

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "badges",
        "Badges",
        "Show indicators in user profiles, as badges",
        now.badges,
        |_| {
            SETTINGS.change(|settings| settings.badges = !settings.badges);
        },
    );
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
