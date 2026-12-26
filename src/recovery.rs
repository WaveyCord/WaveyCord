//! Starts Discord again after a crash. The part of WaveyCord that was at work right before
//! is then left off, as `guard` finds when Discord starts.
use crate::platform;
use std::{
    env, fs, io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use waveycord_mod::guard;

/// After this many crashes within this long, Discord stays closed.
const MOST: usize = 3;
const WITHIN: Duration = Duration::from_secs(10 * 60);
/// How long Discord may take to be gone.
const GONE: Duration = Duration::from_secs(20);

pub struct Recovery {
    /// Discord's report of its last crash, and WaveyCord's note of its last change.
    report: PathBuf,
    note: PathBuf,
    /// When Discord was started again.
    starts: PathBuf,
    log: PathBuf,
    /// When the crash was that is dealt with already.
    seen: Option<u64>,
}

impl Recovery {
    pub fn new(cache: &Path) -> io::Result<Self> {
        let config = guard::config()?;
        let report = config.join(guard::REPORT);
        Ok(Self {
            seen: read(&report).and_then(|report| guard::crashed_at(&report)),
            report,
            note: config.join(guard::OWN).join(guard::NOTES),
            starts: cache.join("restarts"),
            log: cache.join("restart.log"),
        })
    }

    /// Starts Discord again if it crashed since the last look.
    pub fn look(&mut self) -> io::Result<()> {
        let Some(report) = read(&self.report) else {
            return Ok(());
        };
        let at = guard::crashed_at(&report);
        if at.is_none() || at == self.seen {
            return Ok(());
        }
        self.seen = at;
        // One that was started without WaveyCord is not up to us.
        let Some(process) = read(&self.note).and_then(|note| guard::ours(&note, &report)) else {
            return Ok(());
        };
        let started = Instant::now();
        while Path::new("/proc").join(process.to_string()).exists() {
            if started.elapsed() > GONE {
                return Err(io::Error::other("Discord crashed, but does not end"));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if running() {
            return Ok(());
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        let before = fs::read_to_string(&self.starts).unwrap_or_default();
        let Some(starts) = again(&before, now) else {
            return Err(io::Error::other(
                "Discord keeps crashing, so it is not started again",
            ));
        };
        fs::write(&self.starts, starts)?;
        eprintln!("Discord crashed, so it is started again.");
        let log = fs::File::create(&self.log)?;
        Command::new(platform::own()?)
            .arg("launch")
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log)
            .process_group(0)
            .spawn()?;
        Ok(())
    }
}

fn read(path: &Path) -> Option<Vec<u8>> {
    fs::read(path).ok()
}

/// Whether any Discord is running, which a new one would only hand over to.
fn running() -> bool {
    let Ok(processes) = fs::read_dir("/proc") else {
        return false;
    };
    processes.flatten().any(|process| {
        fs::read_link(process.path().join("exe")).is_ok_and(|exe| exe.ends_with("discord-phoenix"))
    })
}

/// The starts to keep a record of, with one `now`, unless there were too many lately.
fn again(before: &str, now: u64) -> Option<String> {
    let mut starts = before
        .lines()
        .filter_map(|line| line.parse::<u64>().ok())
        .filter(|start| now.saturating_sub(*start) < WITHIN.as_secs())
        .collect::<Vec<_>>();
    if starts.len() >= MOST {
        return None;
    }
    starts.push(now);
    Some(starts.iter().map(|start| format!("{start}\n")).collect())
}

/// What tells whether to start Discord again after a crash.
pub fn wanted() -> bool {
    cfg!(target_os = "linux") && env::var_os("WAVEYCORD_NO_RESTART").is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_that_keeps_happening_ends_the_restarts() {
        let one = again("", 1000).unwrap();
        assert_eq!(one, "1000\n");
        let two = again(&one, 1010).unwrap();
        let three = again(&two, 1020).unwrap();
        assert_eq!(again(&three, 1030), None);
        // The first one is long ago by then.
        assert_eq!(again(&three, 1605).unwrap(), "1010\n1020\n1605\n");
        assert_eq!(again("nonsense\n", 5).unwrap(), "5\n");
    }
}
