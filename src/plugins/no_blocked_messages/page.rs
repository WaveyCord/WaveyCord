//! The plugin's settings page.
use super::settings::{SETTINGS, Settings};
use crate::{
    api::App,
    plugins::schema::{self, Setting},
    ui::kit::Page,
};

const SCHEMA: &[Setting<Settings>] = &[
    Setting::Toggle {
        id: "ignore-messages",
        title: "Ignore Messages",
        about: "Completely ignores incoming messages from blocked and ignored (if enabled) users",
        get: |s| s.ignore_messages,
        set: |s, v| s.ignore_messages = v,
        after: None,
    },
    Setting::Toggle {
        id: "apply-to-ignored-users",
        title: "Apply To Ignored Users",
        about: "Additionally apply to 'ignored' users",
        get: |s| s.apply_to_ignored_users,
        set: |s, v| s.apply_to_ignored_users = v,
        after: Some(App::redraw_messages),
    },
];

pub(super) fn draw(page: &mut Page) {
    schema::draw(page, &SETTINGS, SCHEMA);
}
