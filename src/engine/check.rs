//! Tries everything that the plugins need against one version of Discord, without running
//! it: that it is all found, and that each hook passes on all that Discord gives it.
use super::{
    find::{self, arguments},
    index::Index,
};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Something of Discord that plugins need.
pub struct Part {
    pub name: &'static str,
    /// The plugins that go without if it is missing.
    pub plugins: &'static [&'static str],
    pub problem: Option<String>,
}

/// A hooked function, and how many arguments its hook passes on past the first six that
/// are no `f32`.
type Hook = (usize, i64);
type Found = Result<Vec<Hook>, String>;

const EVERY: &[&str] = &["every plugin"];
const TRUST: &str = "AlwaysTrust";
const NAMES: &str = "AnonymiseFileNames";
const CLEAR: &str = "ClearURLs";
const CORE: &str = "CoreUtils";
const GIFS: &str = "GifProviderSwitcher";
const HIDE: &str = "HideMedia";
const LOGGER: &str = "MessageLogger";
const PLATFORMS: &str = "PlatformIndicators";
const READ: &str = "ReadAllNotificationsButton";
const TRANSLATE: &str = "Translate";

pub fn check(index: &Index) -> Vec<Part> {
    let ui = find::ui::find(index);
    let ui = || ui.as_ref().map_err(Clone::clone);
    let nodes = || {
        let style = ui()?.style.as_ref().ok_or("text cannot be styled")?;
        find::node::find(index, style.text_color)
    };
    let messages = || find::message::find(index, &nodes()?);
    let called = |site| {
        let call = index.instruction(site).ok_or("a call is gone")?;
        index.callee(&call).ok_or("a call calls nothing")
    };
    let part = |name, plugins, find: &dyn Fn() -> Found| Part {
        name,
        plugins,
        problem: catch_unwind(AssertUnwindSafe(find))
            .unwrap_or_else(|_| Err("looking for it failed".into()))
            .and_then(|hooks| passes(index, &hooks))
            .err(),
    };
    vec![
        part("Discord's elements", EVERY, &|| {
            let ui = ui()?;
            ui.style.as_ref().ok_or("text cannot be styled")?;
            ui.listen.as_ref().ok_or("nothing can be clicked")?;
            ui.inline.as_ref().ok_or("text cannot be laid out")?;
            let controls = ui.controls.as_ref().ok_or("there are no controls")?;
            controls.looks.as_ref().ok_or("buttons have no looks")?;
            Ok(Vec::new())
        }),
        part("The settings page", EVERY, &|| {
            let found = find::settings::find(index)?;
            Ok(vec![(found.name, 0), (found.draw, 0), (found.visible, 0)])
        }),
        part("Drop-down lists", EVERY, &|| {
            find::select::find(index).map(|_| Vec::new())
        }),
        part("Icons", EVERY, &|| {
            let found = find::icons::find(index)?;
            found.table?;
            Ok(Vec::new())
        }),
        part("Messages", EVERY, &|| Ok(vec![(messages()?.row, 5)])),
        part("Modals", EVERY, &|| {
            let found = find::modal::find(index, ui()?)?;
            found.escape.ok_or("Escape does not close them")?;
            Ok(vec![(found.layer, 0)])
        }),
        part(
            "HTTP requests",
            &[
                NAMES, CLEAR, GIFS, LOGGER, PLATFORMS, READ, TRANSLATE, TRUST,
            ],
            &|| {
                let found = find::http::find(index)?;
                Ok(vec![(found.calls.request, 0), (found.send, 0)])
            },
        ),
        part("Gateway events", &[LOGGER, PLATFORMS, READ], &|| {
            Ok(vec![(find::gateway::find(index)?.register, 0)])
        }),
        part("Context menus", &[HIDE, LOGGER, TRANSLATE], &|| {
            let found = find::menus::find(index)?;
            let [one, other] = found.targets;
            let hooked = [found.message, one, other, found.dm, found.rows];
            Ok(hooked.map(|function| (function, 2)).to_vec())
        }),
        part("Hiding emojis", &[HIDE], &|| {
            let found = find::content::emojis(index)?;
            let rows = found.rows;
            let [one, other] = found.images;
            Ok(vec![
                (found.body, 2),
                (rows.renderer, 1),
                (rows.draw, 1),
                (rows.give, 0),
                (one, 0),
                (other, 0),
            ])
        }),
        part("Hiding stickers", &[HIDE], &|| {
            find::content::stickers(index).map(|_| Vec::new())
        }),
        part("Icons after names", &[PLATFORMS], &|| {
            let messages = messages()?;
            let shared = messages.id + find::message::COUNTED;
            let any = ui()?.div_into_any;
            let found = find::header::find(index, messages.row, shared, any)?;
            Ok(vec![(found.draw, 0)])
        }),
        part("Badges in profiles", &[PLATFORMS], &|| {
            let found = find::badges::find(index, &nodes()?)?;
            Ok(vec![(found.row, 0), (found.draw, 2)])
        }),
        part("Phones in any color", &[PLATFORMS], &|| {
            let found = find::mobile::find(index)?;
            Ok(vec![(found.online, 0), (found.dot, 0)])
        }),
        part("Names of icons when hovering", &[PLATFORMS], &|| {
            find::tooltip::find(index).map(|_| Vec::new())
        }),
        part("Icons as large as the zoom", &[PLATFORMS], &|| {
            find::scale::find(index).map(|_| Vec::new())
        }),
        part("The warning about experiments", &[CORE], &|| {
            Ok(vec![(find::experiments::find(index)?, 8)])
        }),
        part("Server list buttons", &[READ], &|| {
            let found = find::rail::find(index, ui()?.div_into_any)?;
            Ok(vec![(found.draw, 2)])
        }),
        part("Marking servers as read", &[READ], &|| {
            Ok(vec![(find::read::find(index)?.client, 0)])
        }),
        part("Chat bar buttons", &[TRANSLATE], &|| {
            Ok(vec![(find::content::emoji_button(index)?, 0)])
        }),
        part("Link warnings", &[TRUST, CLEAR], &|| {
            let found = find::links::find(index)?;
            Ok(vec![(found.judge, 0), (found.download, 0)])
        }),
        part("Theme colors", &[LOGGER], &|| {
            Ok(vec![(find::theme::find(index)?.colors, 0)])
        }),
        part("Earlier texts of messages", &[LOGGER], &|| {
            let found = find::texts::find(index)?;
            Ok(vec![
                (called(found.draw)?, 1),
                (called(found.child)?, 0),
                (found.buttons, 0),
            ])
        }),
        part("Keeping deleted messages", &[LOGGER], &|| {
            let found = find::deleted::find(index)?;
            Ok(vec![(found.read, 0), (found.begin, 0), (found.remove, 0)])
        }),
    ]
}

/// What a hook does not pass on, Discord reads as whatever was there before.
fn passes(index: &Index, hooks: &[Hook]) -> Result<(), String> {
    for &(function, passed) in hooks {
        let takes = arguments::on_stack(index, function);
        if takes > passed {
            return Err(format!(
                "would crash: {function:#x} takes {takes} arguments off the stack, not {passed}"
            ));
        }
    }
    Ok(())
}
