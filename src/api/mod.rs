//! What plugins change Discord with:
//!
//! - [`views`] patches how any GPUI view draws.
//! - [`menus`] adds items to Discord's own context menus.
//! - [`messages`] adds buttons to the toolbar over a message, and text below it.
//! - [`badges`] adds badges to profiles, among Discord's own.
//! - [`composer`] adds buttons to the chat bar.
//! - [`decorations`] adds icons after the name in a message.
//! - [`deleted`] keeps messages that were deleted.
//! - [`groups`] collapses messages into one line.
//! - [`links`] leaves out warnings about links.
//! - [`paste`] tells what a link pasted over text becomes.
//! - [`activity`] keeps the voice badge of muted servers.
//! - [`crown`] shows the crown of who owns a server.
//! - [`typing`] keeps the dots of someone typing still.
//! - [`parts`] hides a message's emojis.
//! - [`rail`] adds buttons to the server list.
//! - [`read`] marks servers as read.
//! - [`user`] tells who is signed in.
//! - [`mobile`] tells whose status is drawn as a phone.
//! - [`modal`] asks for text in Discord's own modal.
//! - [`http`] sends REST requests through Discord's own client, and intercepts
//!   the client's.
//! - [`experiments`] warns at the top of the page of experiments.
//! - [`flux`] intercepts and dispatches gateway events.
//!
//! A plugin calls [`install`] first, then registers what it needs.
pub mod activity;
pub mod badges;
pub mod composer;
pub mod crown;
pub mod decorations;
pub mod deleted;
pub mod experiments;
pub mod flux;
pub mod groups;
pub mod http;
mod icons;
pub mod links;
pub mod menus;
pub mod messages;
pub mod mobile;
pub mod modal;
pub mod parts;
pub mod paste;
pub mod rail;
pub mod read;
pub mod texts;
pub mod theme;
pub mod typing;
pub mod user;
pub mod views;

use crate::{
    engine::{
        image::Image,
        index::Index,
        patch::{self, AnyPatch, Discord, Version},
    },
    ui,
};
use std::{ffi::c_void, sync::OnceLock};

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

/// Every change to Discord, in the order they go in.
pub static PATCHES: &[&dyn AnyPatch] = &[
    &icons::NAMED,
    &icons::OURS,
    &messages::PATCH,
    &views::PATCH,
    &parts::PATCH,
    &views::STICKERS,
    &views::GRAY,
    &decorations::PATCH,
    &experiments::PATCH,
    &ui::TOOLTIPS,
    &ui::ZOOM,
    &badges::PATCH,
    &mobile::PATCH,
    &rail::PATCH,
    &user::PATCH,
    &user::CLIENTS,
    &read::PATCH,
    &composer::PATCH,
    &menus::PATCH,
    &modal::PATCH,
    &modal::ESCAPE,
    &http::PATCH,
    &links::PATCH,
    &paste::PATCH,
    &typing::PATCH,
    &crown::PATCH,
    &activity::PATCH,
    &theme::PATCH,
    &texts::PATCH,
    &deleted::PATCH,
    &groups::PATCH,
    &flux::PATCH,
];

/// Puts every patch in, once. Only those that plugins cannot do without fail it; another
/// one that does not fit is logged and left out.
pub fn install() -> Result<(), String> {
    static INSTALLED: OnceLock<Result<(), String>> = OnceLock::new();
    INSTALLED
        .get_or_init(|| {
            if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
                return Err(crate::engine::UNSUPPORTED.into());
            }
            let index = Index::new(Image::loaded()?)?;
            let elements = ui::elements().ok_or("Discord's elements were not found")?;
            let discord = Discord::new(&index, Version::running()).with_ui(elements);
            patch::install(PATCHES, &discord)
        })
        .clone()
}
