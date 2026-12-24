use super::{Plugin, Status, WAVY};

pub const PLUGIN: Plugin = Plugin {
    id: "experiments",
    name: "Experiments",
    description: "Show Experiments, Build Overrides, Developer Options, and local staff settings.",
    authors: &[WAVY],
    required: true,
    status: Status::NativeAdapter,
    start: Some(crate::patches::settings::install),
};
