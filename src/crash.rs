//! Notes where Discord gives up on itself, as when it runs into memory that makes no sense:
//! the calls that led there, by their addresses in the program. Nothing else is kept.
//!
//! The program calls the system's `abort` for that, and this library is asked first. The
//! memory may be damaged by then, so nothing here allocates any.
use std::{
    ffi::{CString, c_char, c_int, c_void},
    fmt::{self, Write},
    ops::Range,
    os::unix::ffi::OsStrExt,
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// How much of the stack is looked at, and the most calls that are noted.
const STACK: usize = 1 << 16;
const MOST: usize = 160;

struct Places {
    file: CString,
    /// The code of the program and of this library, and where each starts in memory.
    program: (Range<usize>, usize),
    own: (Range<usize>, usize),
}

static PLACES: OnceLock<Places> = OnceLock::new();

/// Text on the stack. What does not fit is left out.
struct Line {
    text: [u8; 8192],
    length: usize,
}

impl Write for Line {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let room = &mut self.text[self.length..];
        let fits = text.len().min(room.len());
        room[..fits].copy_from_slice(&text.as_bytes()[..fits]);
        self.length += fits;
        Ok(())
    }
}

/// Has crashes noted in `file` from now on.
pub fn start(file: &Path) {
    let maps = std::fs::read_to_string("/proc/self/maps").unwrap_or_default();
    let program = std::env::current_exe().unwrap_or_default();
    let places = code(&maps, &program.to_string_lossy()).zip(code(&maps, "libwaveycord_mod.so"));
    let file = CString::new(file.as_os_str().as_bytes());
    if let (Some((program, own)), Ok(file)) = (places, file) {
        let _ = PLACES.set(Places { file, program, own });
    }
}

/// Where the code of the file whose path ends in `name` is, and where that file starts.
fn code(maps: &str, name: &str) -> Option<(Range<usize>, usize)> {
    let ranges = maps.lines().filter(|line| line.ends_with(name));
    let ranges = ranges.filter_map(|line| {
        let mut fields = line.split_ascii_whitespace();
        let (start, end) = fields.next()?.split_once('-')?;
        let address = |text| usize::from_str_radix(text, 16).ok();
        let runs = fields.next()?.contains('x');
        Some((address(start)?..address(end)?, runs))
    });
    let ranges = ranges.collect::<Vec<_>>();
    let base = ranges.iter().map(|(range, _)| range.start).min()?;
    let runs = || ranges.iter().filter(|(_, runs)| *runs);
    let start = runs().map(|(range, _)| range.start).min()?;
    let end = runs().map(|(range, _)| range.end).max()?;
    Some((start..end, base))
}

/// Whether the bytes before a place in code may be the call that returns there.
fn follows_call(before: [u8; 7]) -> bool {
    matches!(before, [_, _, 0xE8, ..] | [_, 0xFF, 0x10..=0x17 | 0x90..=0x97, ..])
        || matches!(before[4..], [0xFF, 0x50..=0x57, _] | [_, 0xFF, 0xD0..=0xD7])
        || matches!(before[4..], [_, 0xFF, 0x10..=0x17])
}

/// Puts the calls that `stack` has into `line`.
fn calls(line: &mut Line, places: &Places, stack: &[usize]) {
    let mut count = 0;
    for &word in stack {
        let known = [("", &places.program), ("waveycord ", &places.own)];
        let Some((name, (_, base))) = known
            .into_iter()
            .find(|(_, (code, _))| code.contains(&word) && word - code.start >= 7)
        else {
            continue;
        };
        // SAFETY: seven bytes of mapped code.
        let before = unsafe { ((word - 7) as *const [u8; 7]).read() };
        if follows_call(before) && count < MOST {
            count += 1;
            let _ = writeln!(line, "{name}{:x}", word - base);
        }
    }
}

fn note(places: &Places, stack: &[usize]) {
    let mut line = Line {
        text: [0; 8192],
        length: 0,
    };
    calls(&mut line, places, stack);
    // SAFETY: plain system calls, with a path and a buffer that are still there.
    unsafe {
        let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_TRUNC | libc::O_CLOEXEC;
        let mode: c_int = 0o600;
        let file = libc::open(places.file.as_ptr(), flags, mode);
        if file >= 0 {
            libc::write(file, line.text.as_ptr().cast(), line.length);
            libc::close(file);
        }
        let said = b"[waveycord] Discord gave up. Where is noted in ~/.config/waveycord-mod/last-crash.txt\n";
        libc::write(2, said.as_ptr().cast(), said.len());
    }
}

/// The system's `abort`, which the program finds here first.
#[cfg_attr(test, expect(dead_code, reason = "tests keep the system's own"))]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn abort() -> ! {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if let Some(places) = PLACES.get()
        && !ONCE.swap(true, Ordering::AcqRel)
    {
        let here = 0_usize;
        let start = (&raw const here).addr();
        // SAFETY: the stack of this thread above this call, up to where it ends.
        let stack = unsafe {
            let end = stack_end().unwrap_or(start).min(start + STACK);
            let words = end.saturating_sub(start) / size_of::<usize>();
            std::slice::from_raw_parts(start as *const usize, words)
        };
        note(places, stack);
    }
    // SAFETY: the next `abort` in line is the system's own.
    unsafe {
        let next = libc::dlsym(libc::RTLD_NEXT, c"abort".as_ptr().cast::<c_char>());
        if !next.is_null() {
            std::mem::transmute::<*mut c_void, extern "C" fn() -> !>(next)();
        }
        libc::_exit(134)
    }
}

/// Where this thread's stack ends.
unsafe fn stack_end() -> Option<usize> {
    let mut about = std::mem::MaybeUninit::<libc::pthread_attr_t>::uninit();
    let (mut start, mut size) = (std::ptr::null_mut(), 0);
    // SAFETY: asks about this thread, into places of the right types.
    unsafe {
        if libc::pthread_getattr_np(libc::pthread_self(), about.as_mut_ptr()) != 0 {
            return None;
        }
        let known = libc::pthread_attr_getstack(about.as_ptr(), &mut start, &mut size) == 0;
        libc::pthread_attr_destroy(about.as_mut_ptr());
        known.then(|| start.addr() + size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_found_in_the_list_of_mappings() {
        let maps = "1000-2000 r--p 00000000 00:00 0 /a/program\n\
                    2000-5000 r-xp 00001000 00:00 0 /a/program\n\
                    7000-8000 r-xp 00000000 00:00 0 /a/other\n";
        assert_eq!(code(maps, "/a/program"), Some((0x2000..0x5000, 0x1000)));
        assert_eq!(code(maps, "/a/none"), None);
    }

    #[test]
    fn only_what_follows_a_call_counts() {
        assert!(follows_call([0, 0, 0xE8, 1, 2, 3, 4]));
        assert!(follows_call([0, 0xFF, 0x15, 1, 2, 3, 4]));
        assert!(follows_call([0, 0, 0, 0, 0, 0xFF, 0xD0]));
        assert!(follows_call([0, 0, 0, 0, 0xFF, 0x50, 0x18]));
        assert!(!follows_call([0x90; 7]));
    }
}
