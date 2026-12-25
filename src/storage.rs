//! The files plugins keep, in `~/.config/waveycord-mod`.
use serde::{Serialize, de::DeserializeOwned};
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
};

/// A plugin's settings, read from its file the first time they are needed.
pub struct Kept<T> {
    plugin: &'static str,
    value: OnceLock<Mutex<T>>,
}

impl<T: Clone + Default + Serialize + DeserializeOwned> Kept<T> {
    const FILE: &str = "settings.json";

    pub const fn new(plugin: &'static str) -> Self {
        Self {
            plugin,
            value: OnceLock::new(),
        }
    }

    pub fn get(&self) -> MutexGuard<'_, T> {
        let value = self.value.get_or_init(|| {
            let kept = read(self.plugin, Self::FILE).ok();
            let read = kept.and_then(|kept| match serde_json::from_str(&kept) {
                Ok(value) => Some(value),
                Err(error) => {
                    let plugin = self.plugin;
                    eprintln!("[waveycord] The settings of {plugin} could not be read: {error}");
                    None
                }
            });
            Mutex::new(read.unwrap_or_default())
        });
        value.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the settings and saves them.
    pub fn change(&self, change: impl FnOnce(&mut T)) {
        let kept = {
            let mut value = self.get();
            change(&mut value);
            value.clone()
        };
        let text = serde_json::to_string_pretty(&kept).map_err(io::Error::other);
        if let Err(error) = text.and_then(|text| save(self.plugin, Self::FILE, &text)) {
            eprintln!(
                "[waveycord] The settings of {} were not saved: {error}",
                self.plugin
            );
        }
    }
}

fn directory(plugin: &str) -> io::Result<PathBuf> {
    let base = match env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => {
            PathBuf::from(env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?)
                .join(".config")
        }
    };
    Ok(base.join("waveycord-mod").join(plugin))
}

pub fn read(plugin: &str, name: &str) -> io::Result<String> {
    fs::read_to_string(directory(plugin)?.join(name))
}

/// Replaces `plugin`'s file `name` whole, so a crash cannot leave half of it. Only
/// the user can read it, as it may hold keys.
pub fn save(plugin: &str, name: &str, contents: &str) -> io::Result<()> {
    let directory = directory(plugin)?;
    fs::create_dir_all(&directory)?;
    let partial = directory.join(format!("{name}.partial"));
    // A leftover one would keep the permissions it has.
    match fs::remove_file(&partial) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(&partial)?.write_all(contents.as_bytes())?;
    fs::rename(partial, directory.join(name))
}
