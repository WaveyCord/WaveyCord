//! Reviews of users and servers, which ReviewDB keeps.
//!
//! What asks ReviewDB, what is kept, and what decides are written and tested. Nothing of
//! it shows in Discord yet, so the plugin is still one to come: see the README.
#![expect(dead_code, reason = "nothing shows reviews yet")]
mod auth;
mod entities;
mod rules;
mod service;
mod settings;
#[cfg(test)]
mod tests;
mod wording;

use crate::plugins::Plugin;

pub const PLUGIN: Plugin = Plugin {
    name: "ReviewDB",
    description: "Review other users (Adds a new settings to profiles)",
    required: false,
    lines: Some(1605),
    patches: &[],
    needs: &[],
    start: None,
    controls: None,
    page: None,
};
