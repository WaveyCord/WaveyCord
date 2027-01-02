//! The plugin's settings page.
use super::settings::{SETTINGS, Settings};
use crate::{
    plugins::schema::{self, Setting},
    ui::kit::Page,
};

const SCHEMA: &[Setting<Settings>] = &[
    Setting::Toggle {
        id: "domain",
        title: "Domain",
        about: "Remove the untrusted domain popup when opening links. Sites Discord knows to be \
                dangerous, and links that open other apps, still ask.",
        get: |s| s.domain,
        set: |s, v| s.domain = v,
        after: None,
    },
    Setting::Toggle {
        id: "file",
        title: "File",
        about: "Remove the 'Potentially Dangerous Download' popup when opening links",
        get: |s| s.file,
        set: |s, v| s.file = v,
        after: None,
    },
];

pub(super) fn draw(page: &mut Page) {
    schema::draw(page, &SETTINGS, SCHEMA);
}
