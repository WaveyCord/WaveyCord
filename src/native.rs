use crate::plugins::PLUGINS;
use std::{env, ffi::OsString};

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
    let preparing = env::var_os("WAVEYCORD_PREPARE").as_deref() == Some(std::ffi::OsStr::new("1"));
    // Discord starts itself again for web content, which has nothing to change.
    // What launched us stays in the environment, for when Discord restarts itself.
    if !preparing && is_helper(env::args_os().skip(1)) {
        return;
    }
    // Discord starts itself over at once to have macOS take its memory settings, and marks
    // that. Until then nothing is to be done but to stay in the environment.
    #[cfg(target_os = "macos")]
    if env::var_os("DISCORD_DESKTOP_MALLOC_REEXEC").is_none() {
        return;
    }
    // Child processes must not inherit an injected library of the wrong architecture.
    #[cfg(target_os = "macos")]
    unsafe {
        env::remove_var("DYLD_INSERT_LIBRARIES")
    };
    if !preparing && crate::self_test::run() {
        return;
    }
    if !preparing {
        crate::guard::start();
        crate::broken::ask();
    }
    let begun = std::time::Instant::now();
    let mut prepared = true;
    // The required ones first, as they find what the others draw with.
    let (required, others): (Vec<_>, Vec<_>) = PLUGINS.iter().partition(|plugin| plugin.required);
    for plugin in required.into_iter().chain(others) {
        let Some(start) = plugin.start else { continue };
        if let Some(reason) = crate::broken::why_off(plugin) {
            eprintln!(
                "[waveycord] {} stays off, it is broken on this build: {reason}",
                plugin.name
            );
            continue;
        }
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
    eprintln!("[waveycord] Loaded in {} ms.", begun.elapsed().as_millis());
    if preparing {
        crate::broken::prepare();
        if prepared {
            eprintln!("[waveycord] Preparation complete.");
        }
        std::process::exit(if prepared { 0 } else { 1 });
    }
}

/// Whether `arguments` start one of Discord's helpers rather than the client.
fn is_helper(mut arguments: impl Iterator<Item = OsString>) -> bool {
    arguments.any(|argument| {
        argument == "--webview-cef-host" || argument.as_encoded_bytes().starts_with(b"--type=")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_helpers_are_left_alone() {
        let helper = |arguments: &[&str]| is_helper(arguments.iter().map(OsString::from));
        assert!(helper(&["--webview-cef-host"]));
        assert!(helper(&["--type=zygote", "--no-zygote-sandbox"]));
        assert!(!helper(&[]));
        assert!(!helper(&["--start-minimized", "discord://-/channels/@me"]));
    }
}
