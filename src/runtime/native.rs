use super::boot::{self, Mode};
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
    let mode = if env::var_os("WAVEYCORD_PREPARE").as_deref() == Some(std::ffi::OsStr::new("1")) {
        Mode::Prepare
    } else {
        Mode::Normal
    };
    // Discord starts itself again for web content, which has nothing to change.
    // What launched us stays in the environment, for when Discord restarts itself.
    if mode == Mode::Normal && is_helper(env::args_os().skip(1)) {
        return;
    }
    // Child processes must not inherit an injected library of the wrong architecture.
    #[cfg(target_os = "macos")]
    unsafe {
        env::remove_var("DYLD_INSERT_LIBRARIES")
    };

    let ok = boot::run(mode);
    if mode == Mode::Prepare {
        if ok {
            eprintln!("[waveycord] Preparation complete.");
        }
        std::process::exit(if ok { 0 } else { 1 });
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
