//! The plugin's settings page.
use super::settings::{PROVIDERS, SETTINGS};
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let chosen = SETTINGS.get().provider.clone();
    page.select(
        "provider",
        "GIF provider",
        "",
        &PROVIDERS,
        &chosen,
        |id, _| {
            SETTINGS.change(|settings| settings.provider = id.to_owned());
        },
    );
}
