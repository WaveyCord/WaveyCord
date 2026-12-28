//! The plugin's settings page.
use super::settings::SETTINGS;
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.toggle(
        "ignore-messages",
        "Ignore Messages",
        "Completely ignores incoming messages from blocked and ignored (if enabled) users",
        now.ignore_messages,
        |_| SETTINGS.change(|settings| settings.ignore_messages = !settings.ignore_messages),
    );
    page.toggle(
        "apply-to-ignored-users",
        "Apply To Ignored Users",
        "Additionally apply to 'ignored' users",
        now.apply_to_ignored_users,
        |app| {
            SETTINGS.change(|settings| {
                settings.apply_to_ignored_users = !settings.apply_to_ignored_users;
            });
            app.redraw_messages();
        },
    );
}
