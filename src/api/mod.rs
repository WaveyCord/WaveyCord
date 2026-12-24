//! What plugins change Discord with, after Vencord's APIs:
//!
//! - [`views`] patches how any GPUI view draws.
//! - [`menus`] adds items to Discord's own context menus.
//! - [`messages`] adds buttons to the toolbar over a message, and text below it.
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
mod toolbar;
pub mod views;

use phoenix_hook::image::Image;
use phoenix_sigs::{
    index::{Index, Isa},
    locate::menu::icon_names,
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
            if !matches!(Isa::HOST, Isa::X86_64 { .. }) || cfg!(windows) {
                return Err("only x86-64 builds are supported".into());
            }
            let executable = std::env::current_exe().map_err(|error| error.to_string())?;
            let image: &'static Image<'static> = Box::leak(Box::new(
                unsafe { Image::loaded() }
                    .into_iter()
                    .find(|image| std::path::Path::new(&image.path) == executable)
                    .ok_or("Phoenix image not found")?,
            ));
            let index = Index::new(image, Isa::HOST);
            let _ = ICONS.set(icon_names(index.image)?);
            // Lookups only read, so they run side by side; hooks go in after.
            let (messages, views, menus, modal, http, flux) = std::thread::scope(|scope| {
                let views = scope.spawn(|| views::locate(&index));
                let menus = scope.spawn(|| menus::locate(&index));
                let modal = scope.spawn(|| modal::locate(&index));
                let http = scope.spawn(|| http::locate(&index));
                let flux = scope.spawn(|| flux::locate(&index));
                let messages = messages::locate(&index);
                (
                    messages,
                    views.join(),
                    menus.join(),
                    modal.join(),
                    http.join(),
                    flux.join(),
                )
            });
            messages::install(image, messages?)?;
            views::install(views.unwrap_or_else(panicked)?);
            for (name, result) in [
                (
                    "Context menus",
                    menus
                        .unwrap_or_else(panicked)
                        .and_then(|found| menus::install(image, found)),
                ),
                (
                    "Modals",
                    modal
                        .unwrap_or_else(panicked)
                        .and_then(|found| modal::install(image, found)),
                ),
                (
                    "HTTP",
                    http.unwrap_or_else(panicked)
                        .and_then(|found| http::install(image, found)),
                ),
                // After HTTP, whose allocator it uses.
                (
                    "Gateway events",
                    flux.unwrap_or_else(panicked)
                        .and_then(|found| flux::install(image, found)),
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
