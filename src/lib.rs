pub mod api;
mod broken;
#[cfg(target_os = "linux")]
mod crash;
pub mod elf;
pub mod engine;
pub mod guard;
pub mod host;
mod native;
mod patches;
pub mod plugins;
pub mod report;
mod self_test;
mod storage;
mod style;
mod ui;
mod web;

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
#[cfg_attr(target_os = "windows", unsafe(link_section = ".CRT$XCU"))]
static INIT: extern "C" fn() = native::initialize;
