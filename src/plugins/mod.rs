//! The plugins: those that work, and those still to come.
mod always_trust;
mod anonymise_file_names;
mod clear_urls;
mod core_utils;
mod dev_tools;
mod force_owner_crown;
pub mod hide_media;
mod message_logger;
mod muted_servers_activity_badge;
mod no_blocked_messages;
mod no_masked_url_paste;
mod no_typing_animation;
mod outgoing;
mod planned;
mod platform_indicators;
mod read_all_notifications_button;
pub mod status;
pub mod translate;

use crate::{api::App, engine::patch::AnyPatch, ui::kit::Page};
use std::sync::LazyLock;

pub struct Plugin {
    pub name: &'static str,
    pub description: &'static str,
    pub required: bool,
    /// How many lines the one that is still to be written has in Vencord, if known.
    pub lines: Option<usize>,
    /// The changes to Discord that are only its own.
    pub patches: &'static [&'static dyn AnyPatch],
    /// Those of `api` that it does not work without. What every plugin needs says so itself.
    pub needs: &'static [&'static dyn AnyPatch],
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
            patches: &[],
            needs: &[],
            start: None,
            controls: None,
            page: None,
        });
    let mut plugins = [
        always_trust::PLUGIN,
        anonymise_file_names::PLUGIN,
        clear_urls::PLUGIN,
        core_utils::PLUGIN,
        dev_tools::PLUGIN,
        force_owner_crown::PLUGIN,
        hide_media::PLUGIN,
        message_logger::PLUGIN,
        muted_servers_activity_badge::PLUGIN,
        no_blocked_messages::PLUGIN,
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

/// The patches that plugins have of their own.
pub fn patches() -> Vec<&'static dyn AnyPatch> {
    let on = PLUGINS
        .iter()
        .filter(|plugin| crate::broken::why_off(plugin).is_none());
    let patches = on.flat_map(|plugin| plugin.patches);
    patches.copied().collect()
}

impl Plugin {
    /// Who made this plugin.
    pub fn credit(&self) -> &'static str {
        match self.name {
            "NoBlockedMessages" => "by Gemini Neon, maintained by Wavy",
            _ => CREDIT,
        }
    }

    /// Every patch that it does not work without.
    pub fn all(&self) -> impl Iterator<Item = &'static dyn AnyPatch> {
        self.patches.iter().chain(self.needs).copied()
    }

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
    use std::{
        fs,
        path::{Path, PathBuf},
    };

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
                "DevTools",
                "ForceOwnerCrown",
                "HideMedia",
                "MessageLogger",
                "MutedServersActivityBadge",
                "NoBlockedMessages",
                "NoMaskedUrlPaste",
                "NoTypingAnimation",
                "PlatformIndicators",
                "ReadAllNotificationsButton",
                "Translate",
            ]
        );
    }

    #[test]
    fn plugins_credit_their_model() {
        assert_eq!(
            named("NoBlockedMessages").credit(),
            "by Gemini Neon, maintained by Wavy"
        );
        assert_eq!(named("CoreUtils").credit(), CREDIT);
    }

    #[test]
    fn plugins_are_found_by_name_capitals_and_description() {
        let plugin = named("BetterFolders");
        for search in ["folders", "bf", "sidebar"] {
            assert!(plugin.found_by(search), "{search}");
        }
        assert!(!plugin.found_by("zebra"));
    }

    /// All the code in a folder and those in it, without tests.
    fn code_in(folder: &Path) -> String {
        let files = fs::read_dir(folder).unwrap();
        let files = files.map(|file| file.unwrap().path());
        let files = files.filter(|file| file.file_stem().unwrap() != "tests");
        files
            .map(|file| {
                if file.is_dir() {
                    return code_in(&file);
                }
                fs::read_to_string(file).unwrap()
            })
            .collect()
    }

    /// Reads the plugins' own code for the parts of `api` it names.
    #[test]
    fn plugins_list_every_patch_they_use() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let read = |path: PathBuf| fs::read_to_string(path).unwrap();
        let patched = fs::read_dir(source.join("api"))
            .unwrap()
            .map(|file| file.unwrap().path())
            .filter_map(|path| {
                let code = read(if path.is_dir() {
                    path.join("mod.rs")
                } else {
                    path.clone()
                });
                let patches = code.split("pub(crate) static ").skip(1);
                let shared = patches
                    .map(|patch| patch.split("..").next().unwrap().contains("shared: true"))
                    .collect::<Vec<_>>();
                // One that has a shared patch too is of use without the others.
                let own = !shared.is_empty() && !shared.contains(&true);
                own.then(|| path.file_stem().unwrap().to_str().unwrap().to_owned())
            })
            .collect::<Vec<_>>();
        assert!(
            patched.iter().any(|part| part == "flux")
                && !patched.iter().any(|part| part == "messages")
        );

        for folder in fs::read_dir(source.join("plugins")).unwrap() {
            let folder = folder.unwrap().path();
            if !folder.is_dir() {
                continue;
            }
            let code = code_in(&folder);
            let needs = code
                .split("needs: &[")
                .nth(1)
                .unwrap()
                .split(']')
                .next()
                .unwrap();
            let rest = code.replace(needs, "");
            for part in &patched {
                let named = format!("{part}::");
                let uses = rest.match_indices(&named).any(|(at, _)| {
                    !rest[..at]
                        .ends_with(|before: char| before.is_alphanumeric() || "_.".contains(before))
                });
                let local = folder.join(format!("{part}.rs")).exists();
                assert!(
                    !uses || local || needs.contains(&named),
                    "{} uses {named} but does not list its patch",
                    folder.display()
                );
            }
        }
    }
}
