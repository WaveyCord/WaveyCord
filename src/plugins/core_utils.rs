use super::Plugin;

pub const PLUGIN: Plugin = Plugin {
    name: "CoreUtils",
    description: "Enable Access to Experiments & other dev-only features in Discord!",
    authors: &["Megumin", "V", "Nickyux", "BanTheNons", "Nuckyz"],
    // It opens the page that has ours.
    required: true,
    start: Some(crate::patches::settings::install),
};
