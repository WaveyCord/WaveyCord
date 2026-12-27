//! Tries the engine inside Discord without changing anything that Discord does, for systems
//! that no plugin runs on yet. `scripts/macos-test.sh` starts it, in a copy of Discord.
use crate::{
    engine::{
        find::http,
        hook,
        image::Image,
        index::Index,
        patch::{self, Discord},
    },
    patches,
};
use std::{
    env,
    fs::OpenOptions,
    io::Write,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

type AllocFn = unsafe extern "C" fn(usize, usize) -> *mut u8;

static ALLOC: OnceLock<AllocFn> = OnceLock::new();
static CALLS: AtomicUsize = AtomicUsize::new(0);

/// Where to write what came of it, one line at a time: the system may end the program at any
/// of them.
const REPORT: &str = "WAVEYCORD_SELF_TEST";

/// Whether this run is only for the test, which this then does.
pub fn run() -> bool {
    let Some(report) = env::var_os(REPORT) else {
        return false;
    };
    let say = move |line: &str| {
        let file = OpenOptions::new().create(true).append(true).open(&report);
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{line}");
            let _ = file.sync_all();
        }
    };
    say("ok   WaveyCord was loaded into Discord");
    if let Err(error) = try_engine(&say) {
        say(&format!("FAIL {error}"));
    }
    std::thread::spawn(move || {
        const RUNS: u64 = 20;
        std::thread::sleep(Duration::from_secs(RUNS));
        let calls = CALLS.load(Ordering::Relaxed);
        if ALLOC.get().is_some() {
            let word = if calls > 0 { "ok  " } else { "FAIL" };
            say(&format!("{word} the hook ran {calls} times"));
        }
        say(&format!(
            "ok   Discord was still running after {RUNS} seconds"
        ));
        say("done");
        // Nothing is to be saved, as the profile is thrown away.
        std::process::exit(0);
    });
    true
}

fn try_engine(say: &impl Fn(&str)) -> Result<(), String> {
    let begun = Instant::now();
    let index = Index::new(Image::loaded()?)?;
    let took = begun.elapsed().as_millis();
    say(&format!("ok   read Discord in memory in {took} ms"));

    let parts = patch::check(&patches(), &Discord::new(&index, None));
    let fit = parts.iter().filter(|part| part.problem.is_none()).count();
    say(&format!("ok   {fit} of {} parts fit", parts.len()));

    let alloc = http::find(&index)?.alloc;
    say("...  about to change Discord's code; if this is the last line, macOS did not let it");
    // SAFETY: Discord's own threads have not started, and the detour is like the original.
    let original = unsafe { hook::entry(alloc, alloc_detour as *const () as usize)? };
    // SAFETY: the original, which has this signature.
    let original = unsafe { std::mem::transmute::<usize, AllocFn>(original) };
    let _ = ALLOC.set(original);
    say("ok   Discord's code could be changed");
    Ok(())
}

unsafe extern "C" fn alloc_detour(size: usize, align: usize) -> *mut u8 {
    CALLS.fetch_add(1, Ordering::Relaxed);
    // SAFETY: passed on as it came. Nothing gets here before the original is set, as there is
    // only this thread until then.
    unsafe { ALLOC.wait()(size, align) }
}
