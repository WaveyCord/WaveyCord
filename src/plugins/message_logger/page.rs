//! The plugin's settings page.
use super::settings::{SETTINGS, STYLES};
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    page.select(
        "style",
        "Delete Style",
        "The style of deleted messages",
        &STYLES,
        &now.delete_style,
        |style, app| {
            SETTINGS.change(|settings| style.clone_into(&mut settings.delete_style));
            app.redraw_messages();
        },
    );
    page.toggle(
        "deletes",
        "Log Deletes",
        "Whether to log deleted messages",
        now.log_deletes,
        |_| SETTINGS.change(|settings| settings.log_deletes = !settings.log_deletes),
    );
    page.toggle(
        "collapse",
        "Collapse Deleted",
        "Whether to collapse deleted messages, similar to blocked messages",
        now.collapse_deleted,
        |_| SETTINGS.change(|settings| settings.collapse_deleted = !settings.collapse_deleted),
    );
    page.toggle(
        "edits",
        "Log Edits",
        "Whether to log edited messages",
        now.log_edits,
        |_| SETTINGS.change(|settings| settings.log_edits = !settings.log_edits),
    );
    page.toggle(
        "inline",
        "Inline Edits",
        "Whether to display edit history as part of message content",
        now.inline_edits,
        |app| {
            SETTINGS.change(|settings| settings.inline_edits = !settings.inline_edits);
            app.redraw_messages();
        },
    );
    page.toggle(
        "bots",
        "Ignore Bots",
        "Whether to ignore messages by bots",
        now.ignore_bots,
        |_| SETTINGS.change(|settings| settings.ignore_bots = !settings.ignore_bots),
    );
    page.toggle(
        "self",
        "Ignore Self",
        "Whether to ignore messages by yourself",
        now.ignore_self,
        |_| SETTINGS.change(|settings| settings.ignore_self = !settings.ignore_self),
    );
    page.field(
        "users",
        "Ignore Users",
        "Comma-separated list of user IDs to ignore",
        &now.ignore_users,
        |ids| SETTINGS.change(|settings| ids.clone_into(&mut settings.ignore_users)),
    );
    page.field(
        "channels",
        "Ignore Channels",
        "Comma-separated list of channel IDs to ignore",
        &now.ignore_channels,
        |ids| SETTINGS.change(|settings| ids.clone_into(&mut settings.ignore_channels)),
    );
    page.field(
        "guilds",
        "Ignore Guilds",
        "Comma-separated list of guild IDs to ignore",
        &now.ignore_guilds,
        |ids| SETTINGS.change(|settings| ids.clone_into(&mut settings.ignore_guilds)),
    );
}
