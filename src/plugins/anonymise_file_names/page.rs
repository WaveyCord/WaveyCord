//! The plugin's settings page.
use super::settings::{METHODS, Method, SETTINGS};
use crate::ui::kit::Page;

pub(super) fn draw(page: &mut Page) {
    let now = SETTINGS.get().clone();
    let chosen = METHODS.iter().find(|(.., method)| *method == now.method);
    page.select(
        "method",
        "Anonymising method",
        "",
        &METHODS.map(|(id, label, _)| (id, label)),
        chosen.map_or("", |(id, ..)| id),
        |id, _| {
            if let Some((.., method)) = METHODS.iter().find(|(known, ..)| *known == id) {
                SETTINGS.change(|settings| settings.method = *method);
            }
        },
    );
    match now.method {
        Method::Random => {
            let length = now.length.to_string();
            page.field(
                "length",
                "Random characters length",
                "1 to 64.",
                &length,
                |text| {
                    if let Some(length) =
                        text.parse().ok().filter(|length| (1..=64).contains(length))
                    {
                        SETTINGS.change(|settings| settings.length = length);
                    }
                },
            );
        }
        Method::Consistent => {
            page.field(
                "consistent",
                "Consistent filename",
                "",
                &now.consistent,
                |text| {
                    if !text.is_empty() {
                        SETTINGS.change(|settings| settings.consistent = text.to_owned());
                    }
                },
            );
        }
        Method::Timestamp => {}
    }
}
