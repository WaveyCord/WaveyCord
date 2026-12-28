//! Keeps a rolling log of WaveyCord events, panics, and safety trips in
//! `~/.config/waveycord-mod/logs/waveycord.log`.
use crate::guard;
use std::{
    env, fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, Once, OnceLock, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

/// Rotate the active log once it grows past 2 MiB.
const MAX_BYTES: usize = 2 * 1024 * 1024;
const CURRENT: &str = "waveycord.log";
const PREVIOUS: &str = "waveycord.prev.log";

struct Writer {
    dir: PathBuf,
    file: File,
    written: usize,
}

impl Writer {
    fn open(dir: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        rotate(&dir);
        let file = create_log(&dir.join(CURRENT))?;
        Ok(Self {
            dir,
            file,
            written: 0,
        })
    }

    fn append(&mut self, line: &str) {
        if self.written + line.len() > MAX_BYTES {
            let _ = self.file.flush();
            rotate(&self.dir);
            if let Ok(file) = create_log(&self.dir.join(CURRENT)) {
                self.file = file;
                self.written = 0;
                let notice = format!("{} [waveycord] log rotated\n", now_ms());
                if self.file.write_all(notice.as_bytes()).is_ok() {
                    self.written += notice.len();
                }
            }
        }
        if self.file.write_all(line.as_bytes()).is_ok() {
            self.written += line.len();
        }
    }
}

static WRITER: OnceLock<Mutex<Writer>> = OnceLock::new();
static PANIC_HOOK: Once = Once::new();

/// Starts persistent logging for this session and hooks Rust panics into the log.
pub fn start() {
    let dir = match guard::config() {
        Ok(config) => config.join(guard::OWN).join("logs"),
        Err(error) => {
            eprintln!("[waveycord] Log file disabled: {error}");
            return;
        }
    };
    match Writer::open(dir.clone()) {
        Ok(writer) => {
            let _ = WRITER.set(Mutex::new(writer));
        }
        Err(error) => {
            eprintln!(
                "[waveycord] Log file {} could not be opened: {error}",
                dir.join(CURRENT).display()
            );
            return;
        }
    }
    install_panic_hook();
    let exe = env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|_| "<unknown>".into());
    let built = option_env!("WAVEYCORD_BUILD").unwrap_or(env!("CARGO_PKG_VERSION"));
    file_only(format_args!(
        "session start pid={} build={} exe={}",
        std::process::id(),
        built,
        exe
    ));
}

/// Writes a `[waveycord]` line to both stderr and the persistent log file.
pub fn line(args: fmt::Arguments<'_>) {
    let message = format!("{args}");
    eprintln!("[waveycord] {message}");
    write_entry(&message, false);
}

/// Writes a `[waveycord]` line only to the persistent log file.
pub fn file_only(args: fmt::Arguments<'_>) {
    let message = format!("{args}");
    write_entry(&message, false);
}

fn write_entry(message: &str, non_blocking: bool) {
    let Some(writer) = WRITER.get() else {
        return;
    };
    let formatted = format!("{} [waveycord] {message}\n", now_ms());
    if non_blocking {
        if let Ok(mut guard) = writer.try_lock() {
            guard.append(&formatted);
        }
        return;
    }
    let mut guard = writer.lock().unwrap_or_else(PoisonError::into_inner);
    guard.append(&formatted);
}

fn install_panic_hook() {
    PANIC_HOOK.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let thread = std::thread::current();
            let name = thread.name().unwrap_or("unnamed");
            let payload = info
                .payload()
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                .unwrap_or("<non-string panic>");
            let place = info
                .location()
                .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                .unwrap_or_else(|| "<unknown>".into());
            write_entry(
                &format!("panic on thread '{name}' at {place}: {payload}"),
                true,
            );
            previous(info);
        }));
    });
}

fn rotate(dir: &Path) {
    let current = dir.join(CURRENT);
    if fs::metadata(&current).is_ok_and(|meta| meta.len() > 0) {
        let _ = fs::rename(&current, dir.join(PREVIOUS));
    }
}

fn create_log(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_rotates_on_open_and_size_limit() {
        let dir = env::temp_dir().join(format!(
            "waveycord-log-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = fs::remove_dir_all(&dir);
        let mut first = Writer::open(dir.clone()).unwrap();
        first.append("first session\n");
        drop(first);

        let mut second = Writer::open(dir.clone()).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join(PREVIOUS)).unwrap(),
            "first session\n"
        );
        second.written = MAX_BYTES;
        second.append("after cap\n");
        let current = fs::read_to_string(dir.join(CURRENT)).unwrap();
        assert!(current.contains("log rotated"));
        assert!(current.contains("after cap"));
        let _ = fs::remove_dir_all(&dir);
    }
}
