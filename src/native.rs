use crate::plugins::PLUGINS;
use std::env;

pub extern "C" fn initialize() {
    if env::var_os("WAVEYCORD_ENABLE").as_deref() != Some(std::ffi::OsStr::new("1")) {
        return;
    }
    let Ok(executable) = env::current_exe() else {
        return;
    };
    if !executable
        .file_name()
        .is_some_and(|name| name == "discord-phoenix" || name == "Discord Phoenix")
        && !env::var_os("WAVEYCORD_TARGET").is_some_and(|target| executable.as_os_str() == target)
    {
        return;
    }
    // Child processes must not inherit an injected library of the wrong architecture.
    #[cfg(target_os = "macos")]
    unsafe {
        env::remove_var("DYLD_INSERT_LIBRARIES")
    };
    let mut prepared = true;
    for plugin in PLUGINS {
        let Some(start) = plugin.start else { continue };
        eprintln!("[waveycord] Loading {}...", plugin.name);
        match std::panic::catch_unwind(start) {
            Ok(Ok(())) => eprintln!("[waveycord] {} ready.", plugin.name),
            Ok(Err(error)) => {
                prepared &= !plugin.required;
                eprintln!(
                    "[waveycord] {} unavailable on this build: {error}",
                    plugin.name
                );
            }
            Err(_) => {
                prepared &= !plugin.required;
                eprintln!("[waveycord] {} disabled: discovery panicked.", plugin.name);
            }
        }
    }
    if env::var_os("WAVEYCORD_PREPARE").as_deref() == Some(std::ffi::OsStr::new("1")) {
        if prepared {
            eprintln!("[waveycord] Preparation complete.");
        }
        std::process::exit(if prepared { 0 } else { 1 });
    }
}
