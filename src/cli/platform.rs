use std::{env, ffi::OsString, io, os::unix::process::CommandExt, path::PathBuf, process::Command};

pub const LIBRARY: &str = if cfg!(target_os = "macos") {
    "libwaveycord_mod.dylib"
} else {
    "libwaveycord_mod.so"
};

/// This program, also after a new build took its place.
pub fn own() -> io::Result<PathBuf> {
    let path = env::current_exe()?;
    let name = path.to_string_lossy();
    Ok(name
        .strip_suffix(" (deleted)")
        .map_or_else(|| path.clone(), PathBuf::from))
}

pub fn launch(args: impl Iterator<Item = OsString>) -> io::Result<()> {
    let library = env::current_exe()?.with_file_name(LIBRARY);
    if !library.is_file() {
        return Err(io::Error::other(
            "native library missing; run cargo build first",
        ));
    }
    if let Err(error) = super::updates::spawn() {
        eprintln!("waveycord-mod: background update preparation unavailable: {error}");
    }
    #[cfg(target_os = "macos")]
    {
        Err(Command::new("/bin/bash")
            .arg("-c")
            .arg(include_str!("../../scripts/macos-launch.sh"))
            .arg("waveycord-macos")
            .arg(library)
            .args(args)
            .exec())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let home = env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?;
        let launcher = PathBuf::from(home).join(".local/bin/discord-canary");
        let mut preload = library.into_os_string();
        if let Some(existing) = env::var_os("LD_PRELOAD") {
            preload.push(":");
            preload.push(existing);
        }
        Err(Command::new(launcher)
            .env("WAVEYCORD_ENABLE", "1")
            .env("LD_PRELOAD", preload)
            .args(args)
            .exec())
    }
}
