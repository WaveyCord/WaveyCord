pub mod api;
pub mod binary;
pub mod engine;
pub mod guard;
mod patches;
pub mod plugins;
pub mod runtime;
mod ui;

pub use binary::{elf, host};
#[cfg(target_os = "linux")]
pub(crate) use runtime::crash;
pub(crate) use runtime::{broken, native, storage, web};
pub use runtime::{log, report};
pub(crate) use ui::style;

/// Every change to Discord, for trying them against a version of it.
pub fn patches() -> Vec<&'static dyn engine::patch::AnyPatch> {
    [
        patches::settings::PATCHES,
        api::PATCHES,
        &plugins::patches(),
    ]
    .concat()
}

/// The plugins that go without `part` if it does not fit.
pub fn needing(part: &engine::patch::Fit) -> Vec<&'static str> {
    if part.shared {
        return vec!["every plugin"];
    }
    plugins::PLUGINS
        .iter()
        .filter(|plugin| plugin.all().any(|patch| patch.name() == part.name))
        .map(|plugin| plugin.name)
        .collect()
}

#[used]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static INIT: extern "C" fn() = native::initialize;
