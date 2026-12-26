//! Finds what the client mod needs in Discord by what Discord does with it:
//! the text and source files a function names, who calls it and with what.
pub mod activity;
pub mod arguments;
pub mod badges;
pub mod content;
pub mod crown;
pub mod deleted;
pub mod edited;
pub mod experiments;
pub mod gateway;
pub mod groups;
pub mod header;
pub mod http;
pub mod icons;
pub mod inline;
pub mod links;
pub mod menus;
pub mod message;
pub mod mobile;
pub mod modal;
pub mod node;
pub mod paste;
pub mod rail;
pub mod read;
pub mod scale;
pub mod select;
pub mod settings;
pub mod style;
pub mod texts;
pub mod theme;
pub mod tooltip;
pub mod typing;
pub mod ui;
pub mod user;

use super::index::Index;

/// Whether the function at `function` names a place in a source file whose path
/// ends with `file`.
fn names_source(index: &Index, function: usize, file: &str) -> bool {
    index.code(function).iter().any(|instruction| {
        instruction.is_ip_rel_memory_operand()
            && index
                .location(instruction.ip_rel_memory_address() as usize)
                .is_some_and(|location| location.file.ends_with(file))
    })
}

/// The functions that call `target`.
fn calling(index: &Index, target: usize) -> Vec<usize> {
    let mut found = index
        .callers(target)
        .into_iter()
        .filter_map(|site| index.function(site))
        .map(|function| function.start)
        .collect::<Vec<_>>();
    found.dedup();
    found
}
