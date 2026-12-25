//! Discord's modal, the text field in one, and the layer of User Settings that ours
//! is drawn over.
mod escape;
mod field;
mod parts;
mod types;

use crate::engine::{
    find::{calling, names_source, ui::Ui},
    index::Index,
};
use escape::{escape, propagate};
use field::field;
use parts::{converts, most_used, moved, parts};
pub use types::{Escape, Field, Modals};

pub fn find(index: &Index, ui: &Ui) -> Result<Modals, String> {
    let into_any = most_used(
        index,
        index.users(b"leyline::hosted::modal::Modal"),
        "the modal",
    )?;
    let new = most_used(
        index,
        index.users(b"mana-modal").into_iter().filter(|&function| {
            index
                .function(function)
                .is_some_and(|own| own.len() < 0x400)
        }),
        "what makes a modal",
    )?;
    let controls = ui.controls.as_ref().ok_or("there are no buttons")?;
    // Of what goes in a footer, Discord mostly puts buttons.
    let buttoned = calling(index, controls.button_new);
    let footer = index
        .naming("hosted/modal.rs")
        .into_iter()
        .filter(|&function| moved(index, function).is_some())
        .max_by_key(|&function| {
            let users = calling(index, function);
            users.iter().filter(|user| buttoned.contains(user)).count()
        })
        .ok_or("a modal's footer not found")?;
    let child = most_used(
        index,
        calling(index, ui.div_into_any)
            .into_iter()
            .filter(|&function| {
                moved(index, function).is_some()
                    && moved(index, function) == moved(index, footer)
                    && converts(index, function, ui.div_into_any)
            }),
        "what adds to a modal",
    )?;
    let (subtitle, on_close) = parts(&index.code(new))?;
    Ok(Modals {
        new,
        child,
        footer,
        into_any,
        subtitle,
        on_close,
        propagate: propagate(index)?,
        layer: index
            .users(b"settings-layer")
            .into_iter()
            .filter(|&function| names_source(index, function, "nav/layer_host.rs"))
            .max_by_key(|&function| index.function(function).map_or(0, |own| own.len()))
            .ok_or("the layer of the settings not found")?,
        field: field(index)?,
        escape: escape(index)
            .map_err(|error| eprintln!("[waveycord] Escape closes the settings too: {error}"))
            .ok(),
    })
}
