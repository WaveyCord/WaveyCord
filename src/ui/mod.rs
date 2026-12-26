//! Builds our settings page out of Discord's own elements.
mod boxes;
mod buttons;
mod filters;
mod handlers;
pub mod kit;
mod page;
mod rows;
mod strings;
mod symbols;
#[cfg(test)]
mod tests;
mod wording;

pub use boxes::{AnyElement, Div, backdrop, cover, full_column, push_child};
pub use buttons::{Button, button};
pub use handlers::{Handler, PressVtable, pressed};
pub use page::{redraw, render};
pub use rows::{accessory, behind, below, beside, label_first, signs_after, signs_before};
pub use strings::{SharedString, keep};
pub use symbols::{
    display_offset, elements, initialize, set_scale, set_select, set_tooltip, text_offsets,
};
