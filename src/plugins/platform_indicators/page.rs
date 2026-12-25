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
            super::show_badges();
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
    page.toggle(
        "color-mobile-indicator",
        "Color Mobile Indicator",
        "Whether to make the mobile indicator match the color of the user status.",
        now.color_mobile_indicator,
        |app| {
            SETTINGS.change(|settings| {
                settings.color_mobile_indicator = !settings.color_mobile_indicator;
            });
            app.redraw_messages();
        },
    );
}
