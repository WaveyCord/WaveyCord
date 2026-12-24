//! The plugins, after Vencord's: those that work, and those still to come.
mod core_utils;
pub mod hide_media;
mod planned;

use std::sync::LazyLock;

pub struct Plugin {
    /// As in Vencord.
    pub name: &'static str,
    pub description: &'static str,
    /// The authors of Vencord's plugin.
    pub authors: &'static [&'static str],
    pub required: bool,
    /// Starts it, unless it is still to be written.
    pub start: Option<fn() -> Result<(), String>>,
}

/// Credited beside the original authors, for the native version.
const WAVEYCORD: &str = "WaveyCord";

/// Every plugin, sorted by name.
pub static PLUGINS: LazyLock<Vec<Plugin>> = LazyLock::new(|| {
    let planned = planned::PLANNED
        .iter()
        .map(|&(name, description, authors)| Plugin {
            name,
            description,
            authors,
            required: false,
            start: None,
        });
    let mut plugins = [core_utils::PLUGIN, hide_media::PLUGIN]
        .into_iter()
        .chain(planned)
        .collect::<Vec<_>>();
    plugins.sort_by_key(|plugin| plugin.name.to_lowercase());
    plugins
});

impl Plugin {
    pub fn author_names(&self) -> String {
        let mut names = self.authors.to_vec();
        names.push(WAVEYCORD);
        names.join(", ")
    }

    /// Whether `search`, in lowercase, finds it as it would in Vencord: by name, by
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
    fn original_authors_come_before_ours() {
        assert_eq!(named("HideMedia").author_names(), "V, c0nnorgg, WaveyCord");
        for plugin in PLUGINS.iter() {
            assert!(!plugin.authors.is_empty(), "{}", plugin.name);
            assert!(plugin.author_names().ends_with(", WaveyCord"));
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
        assert_eq!(working, ["CoreUtils", "HideMedia"]);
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
