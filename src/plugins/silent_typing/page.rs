//! The plugin's settings page.
use super::settings::{SETTINGS, Settings};
use crate::{
    plugins::schema::{self, Setting},
    ui::kit::Page,
};

const SCHEMA: &[Setting<Settings>] = &[
    Setting::Toggle {
        id: "show-icon",
        title: "Show Icon",
        about: "Show an icon for toggling the plugin",
        get: |s| s.show_icon,
        set: |s, v| s.show_icon = v,
        after: None,
    },
    Setting::Toggle {
        id: "context-menu",
        title: "Context Menu",
        about: "Add option to toggle the functionality in the chat input context menu",
        get: |s| s.context_menu,
        set: |s, v| s.context_menu = v,
        after: None,
    },
    Setting::Toggle {
        id: "is-enabled",
        title: "Is Enabled",
        about: "Toggle functionality",
        get: |s| s.is_enabled,
        set: |s, v| s.is_enabled = v,
        after: None,
    },
    Setting::Text {
        id: "show-typing-in",
        title: "Show Typing In",
        about: "Comma-separated list of channel IDs to always show typing in",
        get: |s| s.show_typing_in.clone(),
        set: |s, v| s.show_typing_in = v,
    },
];

pub(super) fn draw(page: &mut Page) {
    schema::draw(page, &SETTINGS, SCHEMA);
}
