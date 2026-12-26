//! Finds what the client mod needs in Discord by what Discord does with it:
//! the text and source files a function names, who calls it and with what.
pub mod badges;
pub mod content;
pub mod deleted;
pub mod experiments;
pub mod gateway;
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
pub mod rail;
pub mod read;
pub mod scale;
pub mod select;
pub mod settings;
pub mod style;
pub mod texts;
pub mod theme;
pub mod tooltip;
pub mod ui;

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

#[cfg(test)]
mod tests {
    use crate::engine::{image::Image, index::Index};

    /// Against Discord's own binary: `WAVEYCORD_BINARY=... cargo test -- --ignored`.
    #[test]
    #[ignore = "needs WAVEYCORD_BINARY"]
    fn finds_everything_in_discord() {
        let path = std::env::var_os("WAVEYCORD_BINARY").expect("WAVEYCORD_BINARY");
        let index = Index::new(Image::open(path.as_ref()).unwrap()).unwrap();
        let started = std::time::Instant::now();
        let http = super::http::find(&index).unwrap();
        let ui = super::ui::find(&index).unwrap();
        assert!(ui.style.is_some());
        assert!(ui.listen.is_some());
        assert!(ui.inline.is_some());
        assert!(ui.controls.as_ref().unwrap().looks.is_some());
        let modal = super::modal::find(&index, &ui).unwrap();
        assert!(modal.escape.is_some());
        let settings = super::settings::find(&index).unwrap();
        let color = ui.style.as_ref().unwrap().text_color;
        let nodes = super::node::find(&index, color).unwrap();
        let messages = super::message::find(&index, &nodes).unwrap();
        let shared = messages.id + 16;
        let header = super::header::find(&index, messages.row, shared, ui.div_into_any).unwrap();
        println!("{header:x?}");
        println!("{:x?}", super::badges::find(&index, &nodes).unwrap());
        println!("{:x?}", super::mobile::find(&index).unwrap());
        println!("Page {:x}", super::experiments::find(&index).unwrap());
        println!("{:x?}", super::scale::find(&index).unwrap());
        println!("{:x?}", super::tooltip::find(&index).unwrap());
        println!("{:x?}", super::rail::find(&index, ui.div_into_any).unwrap());
        println!("{:x?}", super::read::find(&index).unwrap());
        let menus = super::menus::find(&index).unwrap();
        let emojis = super::content::emojis(&index).unwrap();
        let stickers = super::content::stickers(&index).unwrap();
        println!(
            "emoji button {:x}",
            super::content::emoji_button(&index).unwrap()
        );
        println!("{:x?}", super::select::find(&index).unwrap());
        println!("{:x?}", super::links::find(&index).unwrap());
        println!("{:x?}", super::texts::find(&index).unwrap());
        println!("{:x?}", super::theme::find(&index).unwrap());
        println!("{:x?}", super::deleted::find(&index).unwrap());
        let gateway = super::gateway::find(&index).unwrap();
        let icons = super::icons::find(&index).unwrap();
        assert!(!icons.names.is_empty());
        println!("{:x?}", icons.table.unwrap());
        println!("{http:x?}\n{ui:x?}\n{modal:x?}\n{settings:x?}\n{nodes:x?}");
        println!("{messages:x?}\n{menus:x?}\n{emojis:x?}\n{stickers:x?}");
        println!(
            "gateway: {:x}, {} streams; {} icons",
            gateway.register,
            gateway.streams.len(),
            icons.names.len()
        );
        println!("{:?}", started.elapsed());
    }
}
