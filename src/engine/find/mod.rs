//! Finds what the client mod needs in Discord by what Discord does with it:
//! the text and source files a function names, who calls it and with what.
pub mod arguments;
pub mod badges;
pub mod content;
pub mod edited;
pub mod gateway;
pub mod header;
pub mod http;
pub mod icons;
pub mod inline;
pub mod menus;
pub mod message;
pub mod modal;
pub mod node;
pub mod notice;
pub mod rail;
pub mod read;
pub mod scale;
pub mod select;
pub mod send;
pub mod settings;
pub mod style;
pub mod texts;
pub mod theme;
pub mod tooltip;
pub mod ui;
pub mod user;
pub mod window;

use super::{Query, index::Index};

/// Whether the function at `function` names a place in a source file whose path
/// ends with `file`.
pub(crate) fn names_source(index: &Index, function: usize, file: &str) -> bool {
    Query::new(index).names_source(function, file)
}

/// Whether `function` is the one function that calls `target`. This stops at the first other
/// one: some are called from hundreds of thousands of places.
pub(crate) fn only_calling(index: &Index, target: usize, function: usize) -> bool {
    Query::new(index).only_calling(target, function)
}

/// The functions that call `target`.
pub(crate) fn calling(index: &Index, target: usize) -> Vec<usize> {
    Query::new(index).unique_callers(target)
}
