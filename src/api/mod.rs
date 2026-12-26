//! What plugins change Discord with:
//!
//! - [`views`] patches how any GPUI view draws.
//! - [`menus`] adds items to Discord's own context menus.
//! - [`messages`] adds buttons to the toolbar over a message, and text below it.
//! - [`badges`] adds badges to profiles, among Discord's own.
//! - [`composer`] adds buttons to the chat bar.
//! - [`decorations`] adds icons after the name in a message.
//! - [`deleted`] keeps messages that were deleted.
//! - [`links`] leaves out warnings about links.
//! - [`parts`] hides a message's emojis.
//! - [`rail`] adds buttons to the server list.
//! - [`read`] marks servers as read.
//! - [`mobile`] tells whose status is drawn as a phone.
//! - [`modal`] asks for text in Discord's own modal.
//! - [`http`] sends REST requests through Discord's own client, and intercepts
//!   the client's.
//! - [`experiments`] warns at the top of the page of experiments.
//! - [`flux`] intercepts and dispatches gateway events.
//!
//! A plugin calls [`install`] first, then registers what it needs.
pub mod badges;
pub mod composer;
pub mod decorations;
pub mod deleted;
pub mod experiments;
pub mod flux;
pub mod http;
mod icons;
pub mod links;
pub mod menus;
pub mod messages;
pub mod mobile;
pub mod modal;
pub mod parts;
pub mod rail;
pub mod read;
pub mod texts;
pub mod theme;
pub mod views;

use crate::{
    engine::{find, image::Image, index::Index},
    ui,
};
use std::{any::Any, ffi::c_void, sync::OnceLock};

/// Discord's live `&mut App`, for the length of a click.
pub struct App(*mut c_void);

impl App {
    /// # Safety
    /// `app` is null or the live app GPUI hands a listener.
    pub unsafe fn new(app: *mut c_void) -> Self {
        Self(app)
    }

    pub fn as_ptr(&self) -> *mut c_void {
        self.0
    }

    /// Draws the message `id` again.
    pub fn redraw_message(&self, id: u64) {
        unsafe { messages::redraw(messages::view(id), self.0) };
    }

    /// Draws every message lately seen again.
    pub fn redraw_messages(&self) {
        unsafe { messages::redraw_all(self.0) };
    }
}

pub(crate) use icons::{icon, mana_icon};

fn panicked<T>(_: Box<dyn Any + Send>) -> Result<T, String> {
    Err("lookup panicked".to_owned())
}

/// Hooks Discord for every API, once. Only what plugins cannot do without
/// fails it; a missing menu or modal is logged and left out.
pub fn install() -> Result<(), String> {
    static INSTALLED: OnceLock<Result<(), String>> = OnceLock::new();
    INSTALLED
        .get_or_init(|| {
            if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
                return Err(crate::engine::UNSUPPORTED.into());
            }
            let index = Index::new(Image::loaded()?)?;
            if let Err(error) = icons::install(find::icons::find(&index)?) {
                eprintln!("[waveycord] Our own icons are missing on this build: {error}");
            }
            let (color, _) = ui::text_offsets().ok_or("text cannot be styled")?;
            let elements = ui::elements().ok_or("Discord's elements were not found")?;
            // Lookups only read, so they run side by side; hooks go in after.
            let (
                messages,
                menus,
                modal,
                http,
                flux,
                emojis,
                stickers,
                bar,
                links,
                deleted,
                theme,
                texts,
                read,
            ) = std::thread::scope(|scope| {
                let menus = scope.spawn(|| find::menus::find(&index));
                let modal = scope.spawn(|| find::modal::find(&index, elements));
                let http = scope.spawn(|| find::http::find(&index));
                let flux = scope.spawn(|| flux::locate(&index));
                let emojis = scope.spawn(|| find::content::emojis(&index));
                let stickers = scope.spawn(|| find::content::stickers(&index));
                let deleted = scope.spawn(|| find::deleted::find(&index));
                let texts = scope.spawn(|| find::texts::find(&index));
                let read = scope.spawn(|| find::read::find(&index));
                let theme = scope.spawn(|| find::theme::find(&index));
                let links = scope.spawn(|| find::links::find(&index));
                let bar = scope.spawn(|| find::content::emoji_button(&index));
                let nodes = find::node::find(&index, color);
                let messages = nodes.and_then(|nodes| {
                    let messages = find::message::find(&index, &nodes)?;
                    Ok((messages, nodes))
                });
                (
                    messages,
                    menus.join(),
                    modal.join(),
                    http.join(),
                    flux.join(),
                    emojis.join(),
                    stickers.join(),
                    bar.join(),
                    links.join(),
                    deleted.join(),
                    theme.join(),
                    texts.join(),
                    read.join(),
                )
            });
            let (messages, nodes) = messages?;
            let shared = messages.id + find::message::COUNTED;
            let header = find::header::find(&index, messages.row, shared, elements.div_into_any);
            messages::install(messages)?;
            let drawn = find::badges::find(&index, &nodes);
            views::install(nodes);
            for (name, result) in [
                (
                    "Hiding emojis",
                    emojis
                        .unwrap_or_else(panicked)
                        .and_then(parts::install_emojis),
                ),
                (
                    "Hiding stickers",
                    stickers
                        .unwrap_or_else(panicked)
                        .and_then(views::install_stickers),
                ),
                ("Icons after names", header.and_then(decorations::install)),
                (
                    "The warning about experiments",
                    find::experiments::find(&index).and_then(experiments::install),
                ),
                (
                    "Names of icons when hovering",
                    find::tooltip::find(&index).map(ui::set_tooltip),
                ),
                (
                    "Icons as large as the zoom",
                    find::scale::find(&index).map(ui::set_scale),
                ),
                ("Badges in profiles", drawn.and_then(badges::install)),
                (
                    "Phones in any color",
                    find::mobile::find(&index).and_then(mobile::install),
                ),
                (
                    "Server list buttons",
                    find::rail::find(&index, elements.div_into_any).and_then(rail::install),
                ),
                (
                    "Marking servers as read",
                    read.unwrap_or_else(panicked).and_then(self::read::install),
                ),
                (
                    "Chat bar buttons",
                    bar.unwrap_or_else(panicked).and_then(composer::install),
                ),
                (
                    "Context menus",
                    menus.unwrap_or_else(panicked).and_then(menus::install),
                ),
                (
                    "Modals",
                    modal.unwrap_or_else(panicked).and_then(modal::install),
                ),
                (
                    "HTTP",
                    http.unwrap_or_else(panicked).and_then(http::install),
                ),
                // After HTTP, whose allocator these use.
                (
                    "Link warnings",
                    links.unwrap_or_else(panicked).and_then(links::install),
                ),
                (
                    "Theme colors",
                    theme.unwrap_or_else(panicked).and_then(theme::install),
                ),
                (
                    "Earlier texts of messages",
                    texts.unwrap_or_else(panicked).and_then(texts::install),
                ),
                (
                    "Keeping deleted messages",
                    deleted.unwrap_or_else(panicked).and_then(deleted::install),
                ),
                (
                    "Gateway events",
                    flux.unwrap_or_else(panicked)
                        .and_then(|found| flux::install(&index.image, found)),
                ),
            ] {
                if let Err(error) = result {
                    eprintln!("[waveycord] {name} unavailable on this build: {error}");
                }
            }
            Ok(())
        })
        .clone()
}
