pub mod api;
#[cfg(target_os = "linux")]
mod crash;
pub mod elf;
pub mod engine;
mod guard;
pub mod host;
mod native;
mod patches;
pub mod plugins;
mod storage;
mod style;
mod ui;
mod web;

#[used]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
static INIT: extern "C" fn() = native::initialize;
