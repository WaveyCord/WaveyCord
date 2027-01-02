#[cfg(not(target_os = "macos"))]
use std::os::unix::fs::symlink;
use std::{env, fs, io, path::PathBuf};

#[cfg(target_os = "macos")]
pub fn install(remove: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let home =
        PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?);
    let executable = env::current_exe()?;
    if !remove
        && !executable
            .with_file_name(super::platform::LIBRARY)
            .is_file()
    {
        return Err(io::Error::other(
            "native library missing; run cargo build first",
        ));
    }
    let app = home.join("Applications/Waveycord.app");
    let launcher = app.join("Contents/MacOS/waveycord");
    let plist = app.join("Contents/Info.plist");
    let path = executable
        .to_str()
        .ok_or_else(|| io::Error::other("launcher path is not UTF-8"))?;
    let script = format!(
        "#!/bin/sh\nexec '{}' launch \"$@\"\n",
        path.replace('\'', "'\\''")
    );
    let info = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>CFBundleName</key><string>Waveycord</string><key>CFBundleIdentifier</key><string>local.waveycord.launcher</string><key>CFBundleExecutable</key><string>waveycord</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>\n";
    if app.exists() {
        if fs::read_to_string(&launcher)? != script || fs::read_to_string(&plist)? != info {
            return Err(io::Error::other(
                "refusing to replace a modified or unrelated Waveycord.app",
            ));
        }
    } else if !remove {
        fs::create_dir_all(app.join("Contents/MacOS"))?;
        fs::write(&launcher, script)?;
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755))?;
        fs::write(&plist, info)?;
    }
    if remove && app.exists() {
        fs::remove_file(launcher)?;
        fs::remove_file(plist)?;
        fs::remove_dir(app.join("Contents/MacOS"))?;
        fs::remove_dir(app.join("Contents"))?;
        fs::remove_dir(app)?;
    }
    println!(
        "{}",
        if remove {
            "Removed Waveycord.app; Discord is unchanged."
        } else {
            "Installed ~/Applications/Waveycord.app. Set WAVEYCORD_DISCORD_APP when launching a nonstandard Phoenix bundle."
        }
    );
    Ok(())
}

#[cfg(not(target_os = "macos"))]
pub fn install(remove: bool) -> io::Result<()> {
    let home =
        PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?);
    let executable = env::current_exe()?;
    if !remove
        && !executable
            .with_file_name(super::platform::LIBRARY)
            .is_file()
    {
        return Err(io::Error::other(
            "native library missing; run cargo build first",
        ));
    }
    let launcher = home.join(".local/bin/waveycord-mod");
    let applications = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local/share"))
        .join("applications");
    let desktop = applications.join("waveycord-mod.desktop");
    let path = launcher
        .to_str()
        .ok_or_else(|| io::Error::other("launcher path is not UTF-8"))?;
    if path.contains(['\n', '\r']) {
        return Err(io::Error::other("launcher path contains a newline"));
    }
    let quoted = path
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName=Waveycord (Discord Phoenix)\n\
         Comment=Discord Phoenix with the Waveycord native adapter\n\
         Exec=\"{quoted}\" launch --url -- %u\nIcon=discord-canary\n\
         Categories=Network;InstantMessaging;\nStartupWMClass=discord-canary\nTerminal=false\n"
    );
    let existing_launcher = fs::symlink_metadata(&launcher).is_ok();
    if existing_launcher && fs::read_link(&launcher).ok().as_ref() != Some(&executable) {
        return Err(io::Error::other(
            "refusing to replace a launcher not owned by this build",
        ));
    }
    let existing_entry = fs::read_to_string(&desktop);
    match &existing_entry {
        Ok(contents) if contents != &entry => {
            return Err(io::Error::other(
                "refusing to replace a modified desktop entry",
            ));
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(io::Error::new(error.kind(), error.to_string()));
        }
        _ => {}
    }
    if remove {
        if existing_entry.is_ok() {
            fs::remove_file(desktop)?;
        }
        if existing_launcher {
            fs::remove_file(launcher)?;
        }
        println!("Removed Waveycord shortcuts. Discord's original launcher is unchanged.");
    } else {
        fs::create_dir_all(home.join(".local/bin"))?;
        fs::create_dir_all(applications)?;
        if !existing_launcher {
            symlink(executable, launcher)?;
        }
        if existing_entry.is_err() {
            use std::io::Write;
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(desktop)?;
            file.write_all(entry.as_bytes())?;
        }
        println!("Installed Waveycord (Discord Phoenix) in the application menu.");
    }
    Ok(())
}
