use super::{Plugin, Status, WAVEYCORD};

pub const PLUGIN: Plugin = Plugin {
    id: "experiments",
    name: "Experiments",
    description: "Show Experiments, Build Overrides, Developer Options, and local staff settings.",
    authors: &[WAVEYCORD],
    required: true,
    status: Status::NativeAdapter,
    start: Some(crate::patches::settings::install),
};
