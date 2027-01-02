//! Explicit multi-stage startup pipeline for the injected library.
//!
//! Dependency direction stays acyclic:
//! `runtime::boot` -> `{patches, api, plugins, ui}` -> `engine`.
use crate::{api, patches, plugins};
use std::time::Instant;

/// Whether the process is booting normally or running headless offset preparation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Normal,
    Prepare,
}

/// Runs the full startup sequence and returns whether all required stages succeeded.
pub fn run(mode: Mode) -> bool {
    if mode == Mode::Normal {
        init_subsystems();
    }

    let begun = Instant::now();
    let host_ok = install_host_ui();
    let api_ok = install_api_and_plugin_patches();
    let plugins_ok = start_plugins(host_ok, api_ok);

    crate::log::line(format_args!(
        "Loaded in {} ms.",
        begun.elapsed().as_millis()
    ));

    if mode == Mode::Prepare {
        crate::broken::prepare();
        crate::engine::offsets::prepare();
    }

    host_ok && plugins_ok
}

fn init_subsystems() {
    crate::log::start();
    crate::guard::start();
    crate::broken::ask();
    crate::engine::offsets::ask();
}

/// Stage 1: installs Discord's Mana UI element hooks and the native settings page.
fn install_host_ui() -> bool {
    match std::panic::catch_unwind(patches::settings::install) {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            crate::log::line(format_args!(
                "Host settings UI unavailable on this build: {error}"
            ));
            false
        }
        Err(_) => {
            crate::log::line(format_args!(
                "Host settings UI disabled: discovery panicked."
            ));
            false
        }
    }
}

/// Stage 2: installs shared `api` patches together with all active plugin-owned patches,
/// then releases the binary index from memory.
fn install_api_and_plugin_patches() -> bool {
    match std::panic::catch_unwind(|| api::install_with(&plugins::patches())) {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            crate::log::line(format_args!(
                "Shared API patches unavailable on this build: {error}"
            ));
            false
        }
        Err(_) => {
            crate::log::line(format_args!(
                "Shared API patches disabled: discovery panicked."
            ));
            false
        }
    }
}

/// Stage 3: starts required plugins first, then optional plugins.
fn start_plugins(host_ok: bool, api_ok: bool) -> bool {
    let mut required_ok = host_ok;
    let (required, others): (Vec<_>, Vec<_>) =
        plugins::PLUGINS.iter().partition(|plugin| plugin.required);

    for plugin in required.into_iter().chain(others) {
        let Some(start) = plugin.start else { continue };
        if let Some(reason) = crate::broken::why_off(plugin) {
            crate::log::line(format_args!(
                "{} stays off, it is broken on this build: {reason}",
                plugin.name
            ));
            continue;
        }
        if plugin.required && !host_ok {
            required_ok = false;
            crate::log::line(format_args!(
                "{} unavailable on this build: host settings UI not ready",
                plugin.name
            ));
            continue;
        }
        if !plugin.required && !api_ok {
            let reason = api::ready()
                .err()
                .unwrap_or_else(|| "shared API not ready".into());
            crate::log::line(format_args!(
                "{} unavailable on this build: {reason}",
                plugin.name
            ));
            continue;
        }
        crate::log::line(format_args!("Loading {}...", plugin.name));
        match std::panic::catch_unwind(start) {
            Ok(Ok(())) => {
                plugins::registry::mark_ready(plugin.name);
                crate::log::line(format_args!("{} ready.", plugin.name));
            }
            Ok(Err(error)) => {
                required_ok &= !plugin.required;
                crate::log::line(format_args!(
                    "{} unavailable on this build: {error}",
                    plugin.name
                ));
            }
            Err(_) => {
                required_ok &= !plugin.required;
                crate::log::line(format_args!("{} disabled: startup panicked.", plugin.name));
            }
        }
    }

    required_ok
}
