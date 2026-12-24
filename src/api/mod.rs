//! What plugins change Discord with, after Vencord's APIs:
//!
//! - [`views`] patches how any GPUI view draws.
//! - [`menus`] adds items to Discord's own context menus.
//! - [`messages`] adds buttons to the toolbar over a message, and text below it.
//! - [`parts`] hides a message's emojis and stickers.
//! - [`modal`] asks for text in Discord's own modal.
//! - [`http`] sends REST requests through Discord's own client, and intercepts
//!   the client's.
//! - [`flux`] intercepts and dispatches gateway events.
//!
//! A plugin calls [`install`] first, then registers what it needs.
pub mod flux;
pub mod http;
pub mod menus;
pub mod messages;
pub mod modal;
pub mod parts;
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

fn panicked<T>(_: Box<dyn Any + Send>) -> Result<T, String> {
    Err("lookup panicked".to_owned())
}

static ICONS: OnceLock<Vec<String>> = OnceLock::new();

/// Discord's id for the Mana icon `name`.
fn icon(name: &str) -> Option<u16> {
    let at = ICONS.get()?.iter().position(|icon| icon == name)?;
    u16::try_from(at).ok()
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
            let _ = ICONS.set(find::icons::find(&index)?);
            let (color, _) = ui::text_offsets().ok_or("text cannot be styled")?;
            let elements = ui::elements().ok_or("Discord's elements were not found")?;
            // Lookups only read, so they run side by side; hooks go in after.
            let (messages, menus, modal, http, flux, emojis, stickers) =
                std::thread::scope(|scope| {
                    let menus = scope.spawn(|| find::menus::find(&index));
                    let modal = scope.spawn(|| find::modal::find(&index, elements));
                    let http = scope.spawn(|| find::http::find(&index));
                    let flux = scope.spawn(|| flux::locate(&index));
                    let emojis = scope.spawn(|| find::content::emojis(&index));
                    let stickers = scope.spawn(|| find::content::stickers(&index));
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
                    )
                });
            let (messages, nodes) = messages?;
            messages::install(messages)?;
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
                        .and_then(parts::install_stickers),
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
                // After HTTP, whose allocator it uses.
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
