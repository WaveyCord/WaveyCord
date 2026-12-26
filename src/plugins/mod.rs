//! The plugins: those that work, and those still to come.
mod always_trust;
mod anonymise_file_names;
mod clear_urls;
mod core_utils;
mod force_owner_crown;
mod gif_provider_switcher;
pub mod hide_media;
mod message_logger;
mod muted_servers_activity_badge;
mod no_masked_url_paste;
mod no_typing_animation;
mod outgoing;
mod planned;
mod platform_indicators;
mod read_all_notifications_button;
pub mod status;
pub mod translate;

use crate::{api::App, ui::kit::Page};
use std::sync::LazyLock;

pub struct Plugin {
    pub name: &'static str,
    pub description: &'static str,
    pub required: bool,
    /// How many lines the one that is still to be written has in Vencord, if known.
    pub lines: Option<usize>,
    /// Starts it, unless it is still to be written.
    pub start: Option<fn() -> Result<(), String>>,
    pub controls: Option<&'static Controls>,
    /// Draws its own settings page, which `kit::open` opens.
    pub page: Option<fn(&mut Page)>,
}

/// What the plugins page does with a plugin that can be turned off.
pub struct Controls {
    /// Whether it started.
    pub ready: fn() -> bool,
    pub enabled: fn() -> bool,
    pub switch: fn(),
    /// Opens its settings, if it has any.
    pub settings: Option<fn(&App)>,
}

/// Who made the plugins.
pub const CREDIT: &str = "by Claude Opus 5.6, maintained by Wavy";

/// Every plugin, sorted by name.
pub static PLUGINS: LazyLock<Vec<Plugin>> = LazyLock::new(|| {
    let planned = planned::PLANNED
        .iter()
        .map(|&(name, description, lines)| Plugin {
            name,
            description,
            required: false,
            lines,
            start: None,
            controls: None,
            page: None,
        });
    let mut plugins = [
        always_trust::PLUGIN,
        anonymise_file_names::PLUGIN,
        clear_urls::PLUGIN,
        core_utils::PLUGIN,
        force_owner_crown::PLUGIN,
        gif_provider_switcher::PLUGIN,
        hide_media::PLUGIN,
        message_logger::PLUGIN,
        muted_servers_activity_badge::PLUGIN,
        no_masked_url_paste::PLUGIN,
        no_typing_animation::PLUGIN,
        platform_indicators::PLUGIN,
        read_all_notifications_button::PLUGIN,
        translate::PLUGIN,
    ]
    .into_iter()
    .chain(planned)
    .collect::<Vec<_>>();
    plugins.sort_by_key(|plugin| plugin.name.to_lowercase());
    plugins
});

impl Plugin {
    /// Whether `search`, in lowercase, finds it: by name, by
    /// the capitals of its name, or by description.
    pub fn found_by(&self, search: &str) -> bool {
        let capitals = self.name.chars().filter(char::is_ascii_uppercase);
        self.name.to_lowercase().contains(search)
            || capitals.collect::<String>().to_lowercase().contains(search)
            || self.description.to_lowercase().contains(search)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> &'static Plugin {
        PLUGINS.iter().find(|plugin| plugin.name == name).unwrap()
    }

    #[test]
    fn every_written_plugin_has_a_status() {
        for plugin in PLUGINS.iter().filter(|plugin| plugin.start.is_some()) {
            assert!(
                status::of(plugin.name).is_some(),
                "{} has no status in STATUS.md",
                plugin.name
            );
        }
    }

    #[test]
    fn plugins_are_whole_sorted_and_listed_once() {
        for two in PLUGINS.windows(2) {
            assert!(two[0].name.to_lowercase() < two[1].name.to_lowercase());
        }
        for plugin in PLUGINS.iter() {
            assert!(!plugin.name.is_empty() && !plugin.description.is_empty());
            assert!(!plugin.required || plugin.start.is_some());
        }
        let working = PLUGINS.iter().filter(|plugin| plugin.start.is_some());
        let working = working.map(|plugin| plugin.name).collect::<Vec<_>>();
        assert_eq!(
            working,
            [
                "AlwaysTrust",
                "AnonymiseFileNames",
                "ClearURLs",
                "CoreUtils",
                "ForceOwnerCrown",
                "GifProviderSwitcher",
                "HideMedia",
                "MessageLogger",
                "MutedServersActivityBadge",
                "NoMaskedUrlPaste",
                "NoTypingAnimation",
                "PlatformIndicators",
                "ReadAllNotificationsButton",
                "Translate",
            ]
        );
    }

    #[test]
    fn plugins_are_found_by_name_capitals_and_description() {
        let plugin = named("BetterFolders");
        for search in ["folders", "bf", "sidebar"] {
            assert!(plugin.found_by(search), "{search}");
        }
        assert!(!plugin.found_by("zebra"));
    }
}
