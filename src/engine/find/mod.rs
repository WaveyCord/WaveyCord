//! Finds what the client mod needs in Discord by what Discord does with it:
//! the text and source files a function names, who calls it and with what.
#[cfg(test)]
mod arguments;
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

        // What the hooks pass on past the first six arguments that are no `f32`.
        let badges = super::badges::find(&index, &nodes).unwrap();
        let texts = super::texts::find(&index).unwrap();
        let mobile = super::mobile::find(&index).unwrap();
        let rail = super::rail::find(&index, ui.div_into_any).unwrap();
        let read = super::read::find(&index).unwrap();
        let links = super::links::find(&index).unwrap();
        let deleted = super::deleted::find(&index).unwrap();
        let called = |site| index.callee(&index.instruction(site).unwrap()).unwrap();
        let hooks = [
            ("a message's row", messages.row, 5),
            ("a message's name", header.draw, 0),
            ("a message's body", emojis.body, 2),
            ("a run of text", emojis.rows.renderer, 1),
            ("an emoji of a row", emojis.rows.draw, 1),
            ("a row's callback", emojis.rows.give, 0),
            ("an emoji", emojis.images[0], 0),
            ("another emoji", emojis.images[1], 0),
            ("a row's text", called(texts.draw), 1),
            ("a row's child", called(texts.child), 0),
            ("a row's buttons", texts.buttons, 0),
            ("a message's menu", menus.message, 2),
            ("a menu", menus.targets[0], 2),
            ("another menu", menus.targets[1], 2),
            ("a chat's menu", menus.dm, 2),
            ("a menu's rows", menus.rows, 2),
            ("a profile's row", badges.row, 0),
            ("a profile's badges", badges.draw, 2),
            ("who is on a phone", mobile.online, 0),
            ("a status", mobile.dot, 0),
            ("the servers", rail.draw, 2),
            ("the client", read.client, 0),
            ("a link", links.judge, 0),
            ("a download", links.download, 0),
            ("a deletion", deleted.read, 0),
            ("a deletion's start", deleted.begin, 0),
            ("a removal", deleted.remove, 0),
            (
                "the experiments",
                super::experiments::find(&index).unwrap(),
                8,
            ),
            (
                "the emoji button",
                super::content::emoji_button(&index).unwrap(),
                0,
            ),
            ("a page's name", settings.name, 0),
            ("a page", settings.draw, 0),
            ("whether a page is shown", settings.visible, 0),
            ("a layer", modal.layer, 0),
            ("a request", http.calls.request, 0),
            ("sending", http.send, 0),
            ("the gateway", gateway.register, 0),
        ];
        let lacking = hooks.into_iter().filter_map(|(name, function, passed)| {
            let takes = super::arguments::on_stack(&index, function);
            println!("{name} {function:x}: takes {takes}, given {passed}");
            (takes > passed).then_some(name)
        });
        assert_eq!(lacking.collect::<Vec<_>>(), [""; 0], "not passed on whole");
    }
}
