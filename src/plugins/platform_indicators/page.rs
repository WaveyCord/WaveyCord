//! The plugin's settings page.
use super::settings::{SETTINGS, Settings, shows};
use crate::{
    api::{App, decorations},
    plugins::schema::{self, Setting},
    ui::kit::Page,
};

fn sync_badges(_: &App) {
    super::show_badges();
}

fn sync_messages(app: &App) {
    decorations::everywhere(shows());
    app.redraw_messages();
}

const SCHEMA: &[Setting<Settings>] = &[
    Setting::Toggle {
        id: "badges",
        title: "Badges",
        about: "Show indicators in user profiles, as badges",
        get: |s| s.badges,
        set: |s, v| s.badges = v,
        after: Some(sync_badges),
    },
    Setting::Toggle {
        id: "messages",
        title: "Messages",
        about: "Show indicators inside messages",
        get: |s| s.messages,
        set: |s, v| s.messages = v,
        after: Some(sync_messages),
    },
    Setting::Toggle {
        id: "color-mobile-indicator",
        title: "Color Mobile Indicator",
        about: "Whether to make the mobile indicator match the color of the user status.",
        get: |s| s.color_mobile_indicator,
        set: |s, v| s.color_mobile_indicator = v,
        after: Some(App::redraw_messages),
    },
];

pub(super) fn draw(page: &mut Page) {
    schema::draw(page, &SETTINGS, SCHEMA);
}
