#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    NativeAdapter,
    Planned,
}

pub struct Plugin {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub status: Status,
    pub authors: &'static [Author],
    pub required: bool,
    pub start: Option<fn() -> Result<(), String>>,
}

impl Plugin {
    pub fn author_names(&self) -> String {
        self.authors
            .iter()
            .map(|author| author.name)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Copy)]
pub struct Author {
    pub name: &'static str,
    pub id: u64,
}

pub const WAVEYCORD: Author = Author {
    name: "Waveycord",
    id: 0,
};

pub const PLUGINS: &[Plugin] = &[
    experiments::PLUGIN,
    hide_media::PLUGIN,
    Plugin {
        id: "quick-reply",
        name: "Quick Reply",
        description: "Keyboard shortcuts for replying to messages.",
        status: Status::Planned,
        authors: &[WAVEYCORD],
        required: false,
        start: None,
    },
    Plugin {
        id: "better-folders",
        name: "Better Folders",
        description: "Additional server folder controls.",
        status: Status::Planned,
        authors: &[WAVEYCORD],
        required: false,
        start: None,
    },
    Plugin {
        id: "copy-message-link",
        name: "Copy Message Link",
        description: "Quick access to message links.",
        status: Status::Planned,
        authors: &[WAVEYCORD],
        required: false,
        start: None,
    },
    Plugin {
        id: "theme-manager",
        name: "Theme Manager",
        description: "Manage local appearance customizations.",
        status: Status::Planned,
        authors: &[WAVEYCORD],
        required: false,
        start: None,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authors_display_names_only_and_keep_ids_in_metadata() {
        assert_eq!(PLUGINS[0].author_names(), "Waveycord");
        assert_eq!(PLUGINS[0].authors[0].id, 0);
    }

    #[test]
    fn catalog_has_unique_ids_and_only_working_plugins_have_adapters() {
        for (index, plugin) in PLUGINS.iter().enumerate() {
            assert!(!plugin.id.is_empty());
            assert!(!plugin.name.is_empty());
            assert!(!plugin.description.is_empty());
            assert!(!plugin.authors.is_empty());
            assert!(plugin.authors.iter().all(|author| author.id == 0));
            assert_eq!(
                plugin.start.is_some(),
                plugin.status == Status::NativeAdapter
            );
            assert!(!plugin.required || plugin.start.is_some());
            assert!(PLUGINS[..index].iter().all(|other| other.id != plugin.id));
        }
        assert_eq!(PLUGINS[0].id, "experiments");
        assert_eq!(PLUGINS[0].status, Status::NativeAdapter);
        assert_eq!(PLUGINS[1].id, "hide-media");
        assert_eq!(PLUGINS[1].status, Status::NativeAdapter);
        assert!(
            PLUGINS[2..]
                .iter()
                .all(|plugin| plugin.status == Status::Planned)
        );
    }
}
mod experiments;
pub mod hide_media;
