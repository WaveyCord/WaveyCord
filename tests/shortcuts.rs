#[cfg(target_os = "linux")]
use std::os::unix::fs::symlink;
// Windows has no shortcut of ours yet.
#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::{fs, path::PathBuf, process::Command};

#[cfg(target_os = "linux")]
#[test]
fn installs_idempotently_and_preserves_unrelated_or_modified_files() {
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("shortcut-tests-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let run = |command| {
        Command::new(env!("CARGO_BIN_EXE_waveycord-mod"))
            .arg(command)
            .env("HOME", &home)
            .env("XDG_DATA_HOME", home.join("share"))
            .output()
            .unwrap()
    };
    assert!(run("install").status.success());
    let launcher = home.join(".local/bin/waveycord-mod");
    let desktop = home.join("share/applications/waveycord-mod.desktop");
    let original = home.join("share/applications/discord-canary.desktop");
    fs::write(&original, "original Discord shortcut").unwrap();
    let entry = fs::read_to_string(&desktop).unwrap();
    assert!(entry.contains(" launch --url -- %u"));
    assert!(run("install").status.success());
    fs::write(&desktop, "user changes").unwrap();
    assert!(!run("install").status.success());
    assert!(!run("uninstall").status.success());
    assert_eq!(fs::read_to_string(&desktop).unwrap(), "user changes");
    fs::write(&desktop, entry).unwrap();
    assert!(run("uninstall").status.success());
    assert!(!launcher.exists());
    assert!(!desktop.exists());
    assert_eq!(
        fs::read_to_string(&original).unwrap(),
        "original Discord shortcut"
    );
    symlink("/unrelated-launcher", &launcher).unwrap();
    assert!(!run("install").status.success());
    assert_eq!(
        fs::read_link(&launcher).unwrap(),
        PathBuf::from("/unrelated-launcher")
    );
    fs::remove_dir_all(home).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn mac_app_install_is_idempotent_and_preserves_modified_launchers() {
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("mac-shortcut-tests-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let run = |command| {
        Command::new(env!("CARGO_BIN_EXE_waveycord-mod"))
            .arg(command)
            .env("HOME", &home)
            .output()
            .unwrap()
    };
    assert!(run("install").status.success());
    assert!(run("install").status.success());
    let launcher = home.join("Applications/Waveycord.app/Contents/MacOS/waveycord");
    let original = fs::read_to_string(&launcher).unwrap();
    fs::write(&launcher, "user changes").unwrap();
    assert!(!run("install").status.success());
    assert!(!run("uninstall").status.success());
    assert_eq!(fs::read_to_string(&launcher).unwrap(), "user changes");
    fs::write(&launcher, original).unwrap();
    assert!(run("uninstall").status.success());
    fs::remove_dir_all(home).unwrap();
}
