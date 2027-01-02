//! Keeps a crash from happening twice, and pauses or disables parts that stall or panic the UI.
//!
//! A crash cannot be undone while it happens: Discord's memory may already be
//! damaged. What we changed right before it is noted as we go, so at the next
//! start that part is left off, until either WaveyCord or Discord changes.
mod lag;

use crate::log;
use std::{
    env, fs, io,
    os::fd::AsRawFd,
    path::PathBuf,
    sync::{
        OnceLock,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// A part of WaveyCord that can be left off by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Part {
    Page = 1,
    Modal,
    Menus,
    Toolbar,
    Media,
    Stickers,
    Emojis,
    Composer,
    Edits,
    Names,
    Rail,
    Badges,
    Experiments,
    Groups,
    Rows,
    Blocked,
    Send,
}

pub(crate) const PART_COUNT: usize = 17;

const PARTS: [Part; PART_COUNT] = [
    Part::Page,
    Part::Modal,
    Part::Menus,
    Part::Toolbar,
    Part::Media,
    Part::Stickers,
    Part::Emojis,
    Part::Composer,
    Part::Edits,
    Part::Names,
    Part::Rail,
    Part::Badges,
    Part::Experiments,
    Part::Groups,
    Part::Rows,
    Part::Blocked,
    Part::Send,
];

impl Part {
    pub(crate) const fn index(self) -> usize {
        (self as usize) - 1
    }
}

/// How long after we changed something a crash is put down to it.
const BLAME: u64 = 3000;

/// What is kept in memory that outlives the process.
#[repr(C)]
struct Note {
    process: AtomicU32,
    part: AtomicU32,
    at: AtomicU64,
}

static NOTE: OnceLock<&'static Note> = OnceLock::new();
static OFF: OnceLock<Vec<Part>> = OnceLock::new();

/// Notes that `part` is changing what Discord does.
pub fn acting(part: Part) {
    if let Some(note) = NOTE.get() {
        note.at.store(now(), Ordering::Relaxed);
        note.part.store(part as u32, Ordering::Release);
    }
}

/// Whether `part` may run, not having crashed this version or tripped UI safety.
pub fn allowed(part: Part) -> bool {
    !OFF.get().is_some_and(|off| off.contains(&part)) && lag::allowed(part)
}

/// Records a caught panic in `part` and disables it for the session if panics repeat.
pub fn panicked(part: Part, context: &str) {
    lag::panicked(part, context);
}

/// Records WaveyCord's own UI-thread work duration for `part`, pausing or disabling it
/// if it stalls or saturates the UI thread.
pub fn record_ui(part: Part, elapsed: Duration) {
    lag::record_ui(part, elapsed);
}

/// Looks at how the last run ended, then starts taking notes for this one.
pub fn start() {
    if let Err(error) = begin() {
        log::line(format_args!("The crash guard is off: {error}"));
    }
}

/// Below the user's configuration: ours, and what Discord's own crash reporter leaves.
pub const OWN: &str = "waveycord-mod";
pub const NOTES: &str = "last-change";
pub const REPORT: &str = "discordcanary/phoenix/crashes/native-crash.json";

pub fn config() -> io::Result<PathBuf> {
    if let Some(path) = env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(path));
    }
    let home = env::var_os("HOME").ok_or_else(|| io::Error::other("HOME is not set"))?;
    Ok(PathBuf::from(home).join(".config"))
}

fn begin() -> io::Result<()> {
    let config = config()?;
    let own = config.join(OWN);
    fs::create_dir_all(&own)?;
    let (notes, list) = (own.join(NOTES), own.join("left-off.txt"));
    let version = version()?;
    // A crash of another build says nothing about this one.
    let last = own.join("last-build.txt");
    let same = fs::read_to_string(&last).is_ok_and(|last| last == version);
    fs::write(&last, &version)?;
    let mut off = fs::read_to_string(&list)
        .map(|text| read(&text, &version))
        .unwrap_or_default();
    let crash = fs::read(config.join(REPORT));
    if same && let (Ok(note), Ok(crash)) = (fs::read(&notes), crash) {
        if let Some(pid) = ours(&note, &crash) {
            log::file_only(format_args!(
                "previous run pid={pid} ended with a native crash report"
            ));
        }
        if let Some(part) = blamed(&note, &crash)
            && !off.contains(&part)
        {
            log::line(format_args!(
                "{part:?} crashed Discord last time, so it stays off."
            ));
            off.push(part);
            let lines = off.iter().map(|part| format!("{part:?}\n"));
            fs::write(&list, format!("{version}\n{}", lines.collect::<String>()))?;
        }
    }
    if !off.is_empty() {
        log::file_only(format_args!("Crash guard keeping off: {off:?}"));
    }
    let _ = OFF.set(off);
    #[cfg(target_os = "linux")]
    crate::crash::start(&own.join("last-crash.txt"));

    let file = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&notes)?;
    file.set_len(size_of::<Note>() as u64)?;
    // SAFETY: a shared mapping of a file of that size, kept for good.
    let note = unsafe {
        let mapped = libc::mmap(
            std::ptr::null_mut(),
            size_of::<Note>(),
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            file.as_raw_fd(),
            0,
        );
        if mapped == libc::MAP_FAILED {
            return Err(io::Error::last_os_error());
        }
        &*mapped.cast::<Note>()
    };
    note.part.store(0, Ordering::Relaxed);
    note.process.store(std::process::id(), Ordering::Release);
    let _ = NOTE.set(note);
    Ok(())
}

/// Tells one pairing of WaveyCord and Discord from another.
fn version() -> io::Result<String> {
    let discord = env::current_exe()?;
    let built = option_env!("WAVEYCORD_BUILD").unwrap_or(env!("CARGO_PKG_VERSION"));
    let size = fs::metadata(&discord)?.len();
    // The library itself, as it changes with every build of ours.
    let own = fs::read_to_string("/proc/self/maps")
        .ok()
        .and_then(|maps| {
            let line = maps.lines().find(|line| line.contains("waveycord_mod"))?;
            let path = &line[line.find('/')?..];
            fs::metadata(path).ok()?.modified().ok()
        })
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_secs());
    Ok(format!("{built} {own} {size}"))
}

/// The parts in `text` that were left off, if that was for this same `version`.
fn read(text: &str, version: &str) -> Vec<Part> {
    let mut lines = text.lines();
    if lines.next() != Some(version) {
        return Vec::new();
    }
    lines
        .filter_map(|line| PARTS.into_iter().find(|part| format!("{part:?}") == line))
        .collect()
}

fn number(note: &[u8], at: usize) -> Option<u32> {
    let bytes = note.get(at..at + 4)?;
    Some(u32::from_ne_bytes(bytes.try_into().ok()?))
}

/// When the crash was that Discord's `report` is of, in milliseconds.
pub fn crashed_at(report: &[u8]) -> Option<u64> {
    let report = serde_json::from_slice::<serde_json::Value>(report).ok()?;
    report["at_ms"].as_u64()
}

/// The process that crashed, if it is the one with WaveyCord that `note` is of.
pub fn ours(note: &[u8], report: &[u8]) -> Option<u32> {
    let report = serde_json::from_slice::<serde_json::Value>(report).ok()?;
    let process = number(note, 0)?;
    (report["pid"].as_u64()? == u64::from(process)).then_some(process)
}

/// The part that changed something right before `crash`, if `note` is of the
/// process that crashed.
fn blamed(note: &[u8], crash: &[u8]) -> Option<Part> {
    let at = u64::from_ne_bytes(note.get(8..16)?.try_into().ok()?);
    let crashed = crashed_at(crash)?;
    let part = number(note, 4)?;
    (ours(note, crash).is_some() && (at..=at.saturating_add(BLAME)).contains(&crashed))
        .then(|| PARTS.into_iter().find(|known| *known as u32 == part))
        .flatten()
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(process: u32, part: u32, at: u64) -> Vec<u8> {
        [
            &process.to_ne_bytes()[..],
            &part.to_ne_bytes(),
            &at.to_ne_bytes(),
        ]
        .concat()
    }

    #[test]
    fn only_what_changed_right_before_a_crash_is_blamed() {
        let crash = br#"{"pid":7,"at_ms":10000,"code":11}"#;
        let stickers = Part::Stickers as u32;
        assert_eq!(
            blamed(&note(7, stickers, 9900), crash),
            Some(Part::Stickers)
        );
        // Long before, after, by another process, and by nothing of ours.
        assert_eq!(blamed(&note(7, stickers, 5000), crash), None);
        assert_eq!(blamed(&note(7, stickers, 10001), crash), None);
        assert_eq!(blamed(&note(8, stickers, 9900), crash), None);
        assert_eq!(blamed(&note(7, 0, 9900), crash), None);
        assert_eq!(blamed(b"", crash), None);
        assert_eq!(blamed(&note(7, stickers, 9900), b"{"), None);
    }

    #[test]
    fn what_was_left_off_is_tried_again_with_another_version() {
        let text = "1 2 3\nStickers\nEmojis\nBlocked\nRows\nNonsense\n";
        assert_eq!(
            read(text, "1 2 3"),
            [Part::Stickers, Part::Emojis, Part::Blocked, Part::Rows]
        );
        assert!(read(text, "1 2 4").is_empty());
    }
}
