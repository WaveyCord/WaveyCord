//! The plugin's settings page.
use super::settings::{SETTINGS, STYLES, Settings};
use crate::{
    api::App,
    plugins::schema::{self, Setting},
    ui::kit::Page,
};

const SCHEMA: &[Setting<Settings>] = &[
    Setting::Select {
        id: "style",
        title: "Delete Style",
        about: "The style of deleted messages",
        options: &STYLES,
        get: |s| s.delete_style.clone(),
        set: |s, v| v.clone_into(&mut s.delete_style),
        after: Some(App::redraw_messages),
    },
    Setting::Toggle {
        id: "deletes",
        title: "Log Deletes",
        about: "Whether to log deleted messages",
        get: |s| s.log_deletes,
        set: |s, v| s.log_deletes = v,
        after: None,
    },
    Setting::Toggle {
        id: "collapse",
        title: "Collapse Deleted",
        about: "Whether to collapse deleted messages, similar to blocked messages",
        get: |s| s.collapse_deleted,
        set: |s, v| s.collapse_deleted = v,
        after: None,
    },
    Setting::Toggle {
        id: "edits",
        title: "Log Edits",
        about: "Whether to log edited messages",
        get: |s| s.log_edits,
        set: |s, v| s.log_edits = v,
        after: None,
    },
    Setting::Toggle {
        id: "inline",
        title: "Inline Edits",
        about: "Whether to display edit history as part of message content",
        get: |s| s.inline_edits,
        set: |s, v| s.inline_edits = v,
        after: Some(App::redraw_messages),
    },
    Setting::Toggle {
        id: "bots",
        title: "Ignore Bots",
        about: "Whether to ignore messages by bots",
        get: |s| s.ignore_bots,
        set: |s, v| s.ignore_bots = v,
        after: None,
    },
    Setting::Toggle {
        id: "self",
        title: "Ignore Self",
        about: "Whether to ignore messages by yourself",
        get: |s| s.ignore_self,
        set: |s, v| s.ignore_self = v,
        after: None,
    },
    Setting::Text {
        id: "users",
        title: "Ignore Users",
        about: "Comma-separated list of user IDs to ignore",
        get: |s| s.ignore_users.clone(),
        set: |s, v| s.ignore_users = v,
    },
    Setting::Text {
        id: "channels",
        title: "Ignore Channels",
        about: "Comma-separated list of channel IDs to ignore",
        get: |s| s.ignore_channels.clone(),
        set: |s, v| s.ignore_channels = v,
    },
    Setting::Text {
        id: "guilds",
        title: "Ignore Guilds",
        about: "Comma-separated list of guild IDs to ignore",
        get: |s| s.ignore_guilds.clone(),
        set: |s, v| s.ignore_guilds = v,
    },
];

pub(super) fn draw(page: &mut Page) {
    schema::draw(page, &SETTINGS, SCHEMA);
}
