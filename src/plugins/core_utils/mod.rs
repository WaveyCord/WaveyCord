use crate::plugins::Plugin;

pub const PLUGIN: Plugin = Plugin {
    name: "CoreUtils",
    description: "Enable Access to Experiments & other dev-only features in Discord!",
    // It opens the page that has ours.
    required: true,
    start: Some(crate::patches::settings::install),
    controls: None,
    page: None,
};
