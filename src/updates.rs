use crate::platform::LIBRARY;
use std::{
    collections::hash_map::DefaultHasher,
    env, fs,
    hash::{Hash, Hasher},
    io,
    os::{fd::AsRawFd, unix::process::CommandExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, UNIX_EPOCH},
};

fn cache() -> io::Result<PathBuf> {
    let home =
        PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?);
    let path = if cfg!(target_os = "macos") {
        home.join("Library/Caches/Waveycord/updates")
    } else {
        env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".cache"))
            .join("waveycord-mod/updates")
    };
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub fn spawn() -> io::Result<()> {
    if env::var_os("WAVEYCORD_PREPARE").is_some() {
        return Ok(());
    }
    let log = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(cache()?.join("watch.log"))?;
    Command::new(env::current_exe()?)
        .arg("watch")
        .env_remove("LD_PRELOAD")
        .env_remove("DYLD_INSERT_LIBRARIES")
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        .process_group(0)
        .spawn()?;
    Ok(())
}

pub fn stop() -> io::Result<()> {
    fs::write(cache()?.join("watch.stop"), "")
}

pub fn prepare(binary: &Path) -> io::Result<()> {
    let binary = binary.canonicalize()?;
    let library = env::current_exe()?.with_file_name(LIBRARY);
    if !library.is_file() {
        return Err(io::Error::other(
            "native library missing; run cargo build first",
        ));
    }
    #[cfg(target_os = "linux")]
    let mut command = {
        let mut command = Command::new(&binary);
        command.env("LD_PRELOAD", &library);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let bundle = binary
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .ok_or_else(|| io::Error::other("expected a Phoenix .app/Contents/MacOS executable"))?;
        let mut command = Command::new(env::current_exe()?);
        command.arg("launch").env("WAVEYCORD_DISCORD_APP", bundle);
        command
    };
    let log_path = cache()?.join(format!("prepare-{}.log", std::process::id()));
    let log = fs::File::create(&log_path)?;
    let mut child = command
        .arg("--help")
        .env("WAVEYCORD_ENABLE", "1")
        .env("WAVEYCORD_PREPARE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .process_group(0)
        .spawn()?;
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > Duration::from_secs(30) {
            // Stop the signing/launcher subprocesses too, not only their parent shell.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            child.wait()?;
            return Err(io::Error::other("update preparation timed out"));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let log = fs::read_to_string(&log_path)?;
    fs::remove_file(log_path)?;
    if !status.success() || !log.contains("[waveycord] Preparation complete.") {
        return Err(io::Error::other(format!(
            "{}: {}",
            binary.display(),
            log.trim()
        )));
    }
    println!("Prepared {}", binary.display());
    Ok(())
}

fn downloaded(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut binaries = Vec::new();
    if !root.exists() {
        return Ok(binaries);
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(version) = name.to_str().and_then(|name| name.strip_prefix("phoenix-")) else {
            continue;
        };
        let parts = version.split('.').collect::<Vec<_>>();
        if parts.len() != 3
            || parts
                .iter()
                .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
        {
            continue;
        }
        #[cfg(target_os = "linux")]
        {
            let binary = entry.path().join("bin/discord-phoenix");
            if binary.is_file() {
                binaries.push(binary);
            }
        }
        #[cfg(target_os = "macos")]
        for bundle in fs::read_dir(entry.path())? {
            let bundle = bundle?.path();
            if bundle
                .extension()
                .is_some_and(|extension| extension == "app")
                && let Ok(binary) = bundle_executable(&bundle)
            {
                binaries.push(binary);
            }
        }
    }
    Ok(binaries)
}

#[cfg(target_os = "macos")]
fn bundle_executable(bundle: &Path) -> io::Result<PathBuf> {
    let output = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", "Print :CFBundleExecutable"])
        .arg(bundle.join("Contents/Info.plist"))
        .output()?;
    let name = String::from_utf8_lossy(&output.stdout);
    let name = name.trim();
    if !output.status.success() || name.is_empty() || name.contains('/') {
        return Err(io::Error::other("invalid Phoenix bundle executable"));
    }
    Ok(bundle.join("Contents/MacOS").join(name))
}

fn signature(binary: &Path, library: &Path) -> io::Result<String> {
    let mut signature = String::new();
    for path in [binary, library] {
        let metadata = fs::metadata(path)?;
        let modified = metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?;
        signature.push_str(&format!("{}:{};", metadata.len(), modified.as_nanos()));
    }
    Ok(signature)
}

pub fn watch() -> io::Result<()> {
    let cache = cache()?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(cache.join("watch.lock"))?;
    // The descriptor holds this lock until the watcher exits.
    // One that is there already may be of an older build, so this one takes over.
    let started = Instant::now();
    while unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        let error = io::Error::last_os_error();
        if error.kind() != io::ErrorKind::WouldBlock {
            return Err(error);
        }
        if started.elapsed() > Duration::from_secs(60) {
            return Ok(());
        }
        fs::write(cache.join("watch.stop"), "")?;
        std::thread::sleep(Duration::from_millis(500));
    }
    match fs::remove_file(cache.join("watch.stop")) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let home =
        PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?);
    let root = home.join(if cfg!(target_os = "macos") {
        "Library/Application Support/discordcanary"
    } else {
        ".config/discordcanary"
    });
    let library = crate::platform::own()?.with_file_name(LIBRARY);
    #[cfg(target_os = "linux")]
    let mut recovery = crate::recovery::wanted()
        .then(|| crate::recovery::Recovery::new(&cache))
        .transpose()?;
    loop {
        if cache.join("watch.stop").exists() {
            return Ok(());
        }
        #[cfg(target_os = "linux")]
        if let Some(Err(error)) = recovery.as_mut().map(crate::recovery::Recovery::look) {
            eprintln!("{error}");
        }
        let mut binaries = match downloaded(&root) {
            Ok(binaries) => binaries,
            Err(error) => {
                eprintln!("Cannot inspect downloaded updates: {error}");
                Vec::new()
            }
        };
        #[cfg(target_os = "macos")]
        for bundle in [
            env::var_os("WAVEYCORD_DISCORD_APP").map(PathBuf::from),
            Some(PathBuf::from("/Applications/Discord Phoenix.app")),
            Some(PathBuf::from("/Applications/Discord Development.app")),
            Some(PathBuf::from("/Applications/Discord Canary.app")),
        ]
        .into_iter()
        .flatten()
        {
            if let Ok(binary) = bundle_executable(&bundle)
                && binary.is_file()
            {
                binaries.push(binary);
            }
        }
        binaries.sort_unstable();
        binaries.dedup();
        for binary in binaries {
            let Ok(signature) = signature(&binary, &library) else {
                continue;
            };
            let mut key = DefaultHasher::new();
            binary.hash(&mut key);
            let marker = cache.join(format!("{:016x}.state", key.finish()));
            let previous = fs::read_to_string(&marker).unwrap_or_default();
            if previous == format!("{signature}\nready") {
                continue;
            }
            if previous.starts_with(&format!("{signature}\nfailed"))
                && fs::metadata(&marker)
                    .and_then(|metadata| metadata.modified())
                    .ok()
                    .and_then(|time| time.elapsed().ok())
                    .is_some_and(|elapsed| elapsed < Duration::from_secs(60))
            {
                continue;
            }
            let status = match prepare(&binary) {
                Ok(()) => "ready",
                Err(error) => {
                    eprintln!("Update preparation failed: {error}");
                    "failed"
                }
            };
            let pending = marker.with_extension("pending");
            fs::write(&pending, format!("{signature}\n{status}"))?;
            fs::rename(pending, marker)?;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn ignores_staging_and_incomplete_downloads() {
        let root = env::temp_dir().join(format!("waveycord-updates-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        for name in [
            "phoenix-2.0.1",
            "phoenix-2.0.2.partial",
            "phoenix-2.0.3",
            "phoenix-2.0.",
        ] {
            fs::create_dir_all(root.join(name).join("bin")).unwrap();
        }
        for name in ["phoenix-2.0.1", "phoenix-2.0.2.partial", "phoenix-2.0."] {
            fs::write(root.join(name).join("bin/discord-phoenix"), b"fixture").unwrap();
        }
        assert_eq!(
            downloaded(&root).unwrap(),
            vec![root.join("phoenix-2.0.1/bin/discord-phoenix")]
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn rechecks_when_discord_or_the_mod_changes() {
        let root = env::temp_dir().join(format!("waveycord-signature-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let binary = root.join("phoenix");
        let library = root.join("mod.so");
        fs::write(&binary, b"build one").unwrap();
        fs::write(&library, b"mod one").unwrap();
        let first = signature(&binary, &library).unwrap();
        fs::write(&binary, b"newer build").unwrap();
        let second = signature(&binary, &library).unwrap();
        assert_ne!(first, second);
        fs::write(&library, b"newer mod").unwrap();
        assert_ne!(second, signature(&binary, &library).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
}
