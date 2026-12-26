//! The plugin's settings page.
use super::settings::{FORMATS, SETTINGS};
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let chosen = SETTINGS.get().format.clone();
    page.select(
        "format",
        "Format",
        "The timer format. This can be any valid moment.js format",
        &FORMATS,
        &chosen,
        |id, _| {
            SETTINGS.change(|settings| settings.format = id.to_owned());
        },
    );
}
