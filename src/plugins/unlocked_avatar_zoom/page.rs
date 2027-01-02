//! The plugin's settings page.
use super::settings::{MAX_ZOOM, MIN_ZOOM, SETTINGS, clamp_multiplier};
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let chosen = SETTINGS.get().multiplier().to_string();
    let options: Vec<(String, String)> = (MIN_ZOOM..=MAX_ZOOM)
        .map(|value| (value.to_string(), format!("{value}x")))
        .collect();
    page.select(
        "zoom-multiplier",
        "Zoom multiplier",
        "Maximum zoom level in the avatar crop tool",
        &options,
        &chosen,
        |value, _| {
            if let Ok(parsed) = value.parse::<u8>() {
                SETTINGS.change(|settings| settings.zoom_multiplier = clamp_multiplier(parsed));
            }
        },
    );
}
