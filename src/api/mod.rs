//! What plugins change Discord with:
//!
//! - [`views`] patches how any GPUI view draws.
//! - [`menus`] adds items to Discord's own context menus.
//! - [`messages`] adds buttons to the toolbar over a message, and text below it.
//! - [`badges`] adds badges to profiles, among Discord's own.
//! - [`composer`] adds buttons to the chat bar.
//! - [`decorations`] adds icons after the name in a message.
//! - [`rail`] adds buttons to the server list.
//! - [`user`] tells who is signed in.
//! - [`modal`] asks for text in Discord's own modal.
//! - [`http`] sends REST requests through Discord's own client, and intercepts
//!   the client's.
//! - [`flux`] intercepts and dispatches gateway events.
//!
//! A plugin calls [`install`] first, then registers what it needs. What only one plugin
//! changes is a patch of its own, next to it.
pub mod badges;
pub mod composer;
pub mod decorations;
pub mod flux;
pub mod http;
mod icons;
pub mod menus;
pub mod messages;
pub mod modal;
mod notice;
pub mod rail;
pub mod texts;
pub mod theme;
pub mod user;
pub mod views;

use crate::{
    engine::{
        self,
        patch::{self, AnyPatch, Discord, Version},
    },
    plugins, ui,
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

    /// Draws `view` again.
    pub fn redraw_view(&self, view: messages::ViewId) {
        unsafe { messages::redraw(Some(view), self.0) };
    }

    /// Draws every message lately seen again.
    pub fn redraw_messages(&self) {
        unsafe { messages::redraw_all(self.0) };
    }
}

pub(crate) use icons::{icon, mana_icon};

/// The changes to Discord that more than one plugin is there for, in the order they go in.
/// Those of single plugins come after.
pub static PATCHES: &[&dyn AnyPatch] = &[
    &icons::NAMED,
    &icons::OURS,
    &messages::PATCH,
    &views::PATCH,
    &views::STICKERS,
    &views::GRAY,
    &decorations::PATCH,
    &ui::TOOLTIPS,
    &ui::ZOOM,
    &badges::PATCH,
    &rail::PATCH,
    &user::PATCH,
    &user::CLIENTS,
    &composer::PATCH,
    &menus::PATCH,
    &modal::PATCH,
    &modal::ESCAPE,
    &http::PATCH,
    &theme::PATCH,
    &texts::PATCH,
    &flux::PATCH,
    &notice::PATCH,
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
            let index = engine::running()?;
            let elements = ui::elements().ok_or("Discord's elements were not found")?;
            let discord = Discord::new(&index, Version::running()).with_ui(elements);
            let installed = patch::install(&[PATCHES, &plugins::patches()].concat(), &discord);
            // Nothing else looks into it.
            engine::done();
            installed
        })
        .clone()
}
