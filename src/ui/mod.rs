//! Builds our settings page out of Discord's own elements.
mod boxes;
mod buttons;
mod filters;
mod handlers;
pub mod kit;
mod page;
mod rows;
mod strings;
pub(crate) mod style;
mod symbols;
#[cfg(test)]
mod tests;
mod wording;

pub use boxes::{
    AnyElement, Div, add, any, backdrop, cover, full_column, nothing, place, push_child, restyle,
    restyle_line, row, style_of,
};
pub use buttons::{Button, button, shrink};
pub use handlers::{Handler, PressVtable, pressed};
pub use page::{redraw, render};
pub use rows::{accessory, behind, below, beside, label_first, signs_after, signs_before};
pub use strings::{SharedString, keep};
pub use symbols::{
    LISTS, TOOLTIPS, ZOOM, display_offset, elements, initialize, text_offsets, zoom,
};
pub use wording::written;
