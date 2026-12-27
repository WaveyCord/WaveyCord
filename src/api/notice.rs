//! A notice over all of Discord's window, among its own, that says which plugins do not work.
use super::http::memory::HEAP;
use crate::{
    broken,
    engine::{
        find::notice::{self, ANOTHER, NAME, Notices},
        patch::{Patch, Version, function, keep},
    },
    storage,
    ui::{AnyElement, Handler, SharedString, keep as kept},
};
use std::{
    ffi::c_void,
    process::{Command, Stdio},
    ptr,
    sync::{
        LazyLock, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

/// Room for a banner, or for what one is about.
#[repr(C, align(16))]
struct Banner([u8; 0x400]);

/// A `Vec` of notices, and whether there are any.
#[repr(C)]
struct List {
    capacity: usize,
    start: *mut AnyElement,
    length: usize,
    any: bool,
}

#[repr(C)]
struct Button {
    label: SharedString,
    run: [usize; 2],
    /// What else one can have, and this has not.
    none: u16,
    plain: u8,
}

type ListFn = unsafe extern "C" fn(*mut List, *const c_void, *const c_void) -> *mut List;
type NewFn =
    unsafe extern "C" fn(*mut Banner, *const Banner, u8, *const SharedString) -> *mut Banner;
type ButtonFn = unsafe extern "C" fn(*mut Banner, *mut Banner, *mut Button) -> *mut Banner;
type WrapFn =
    unsafe extern "C" fn(*mut AnyElement, *const u8, usize, *mut Banner) -> *mut AnyElement;
type RefreshFn = unsafe extern "C" fn(*mut c_void, *mut c_void);

static LIST: OnceLock<ListFn> = OnceLock::new();
static NEW: OnceLock<NewFn> = OnceLock::new();
static BUTTON: OnceLock<ButtonFn> = OnceLock::new();
static WRAP: OnceLock<WrapFn> = OnceLock::new();
static REFRESH: OnceLock<RefreshFn> = OnceLock::new();
static CLOSE: OnceLock<usize> = OnceLock::new();

pub static PATCH: Patch<Notices> = Patch {
    name: "Notices over the window",
    find: |discord| notice::find(discord.index),
    replacement: &[
        function(|found| found.list, &LIST, list_detour),
        keep(|found| found.new, &NEW),
        keep(|found| found.with_button, &BUTTON),
        keep(|found| found.wrap, &WRAP),
        keep(|found| found.refresh, &REFRESH),
    ],
    ready: |found| {
        let _ = CLOSE.set(found.close);
        Ok(())
    },
    ..Patch::BASE
};

/// Where it is kept which notice was closed last.
const KEPT: [&str; 2] = ["notices", "closed.txt"];

static CLOSED: AtomicBool = AtomicBool::new(false);
static CLOSES: Handler = Handler::new([closes; 3]);
static OPENS: Handler = Handler::new([opens; 3]);

/// What there is to say, which does not change once Discord has started, and what tells it
/// from what was said before.
static SAYS: LazyLock<Option<(&'static str, String)>> = LazyLock::new(|| {
    let (plugins, all_off) = broken::plugins();
    let text = broken::sentence(&plugins, all_off)?;
    let version = Version::running().map(|version| version.to_string());
    let about = format!("{} {}", version.unwrap_or_default(), plugins.join(" "));
    let closed = storage::read(KEPT[0], KEPT[1]).is_ok_and(|closed| closed == about);
    (!closed).then(|| (kept(&text), about))
});

unsafe extern "C" fn list_detour(
    out: *mut List,
    state: *const c_void,
    context: *const c_void,
) -> *mut List {
    unsafe { LIST.wait()(out, state, context) };
    let ours = std::panic::catch_unwind(|| {
        if CLOSED.load(Ordering::Relaxed) {
            return None;
        }
        // SAFETY: on the thread that notices are drawn on.
        unsafe { notice(SAYS.as_ref()?.0) }
    });
    if let Ok(Some(ours)) = ours {
        // SAFETY: the list that was just made.
        unsafe { (*out).add(ours) };
    }
    out
}

impl List {
    /// Puts `notice` before the others.
    unsafe fn add(&mut self, notice: AnyElement) {
        let Some(heap) = HEAP.get() else { return };
        let room = heap.room::<AnyElement>(self.length + 1);
        // SAFETY: Discord's own `Vec`, from its own allocator, which moves to a larger one.
        unsafe {
            room.write(notice);
            ptr::copy_nonoverlapping(self.start, room.add(1), self.length);
            if self.capacity > 0 {
                let size = self.capacity * size_of::<AnyElement>();
                (heap.free)(self.start.cast(), size, align_of::<AnyElement>());
            }
        }
        self.start = room;
        self.length += 1;
        self.capacity = self.length;
        self.any = true;
    }
}

unsafe fn notice(text: &'static str) -> Option<AnyElement> {
    const ID: &str = "waveycord-notice";
    /// That of those about something that does not work, like a missing microphone.
    const LOOK: u8 = 3;
    let (new, wrap, &close) = (NEW.get()?, WRAP.get()?, CLOSE.get()?);
    let mut about = Banner([0; 0x400]);
    let (mut banner, mut other) = (Banner([0; 0x400]), Banner([0; 0x400]));
    let mut out = AnyElement::empty();
    // SAFETY: Discord's own builders, into more room than each takes. What a banner is about
    // is only looked at for its name.
    unsafe {
        let start = (&raw mut about).cast::<u8>();
        start
            .add(NAME)
            .cast::<SharedString>()
            .write(SharedString::new(ID));
        start.add(ANOTHER).write(0xff);
        new(
            &raw mut banner,
            &raw const about,
            LOOK,
            &SharedString::new(text),
        );
        if let Some(with_button) = BUTTON.get().filter(|_| broken::page().is_some()) {
            let mut button = Button {
                label: SharedString::new("See what's broken"),
                run: OPENS.boxed(),
                none: 0xffff,
                plain: 0,
            };
            with_button(&raw mut other, &raw mut banner, &raw mut button);
            std::mem::swap(&mut banner, &mut other);
        }
        (&raw mut banner)
            .cast::<u8>()
            .add(close)
            .cast::<[usize; 2]>()
            .write(CLOSES.boxed());
        wrap(&raw mut out, ID.as_ptr(), ID.len(), &raw mut banner);
    }
    Some(out)
}

unsafe extern "C" fn closes(
    _: *const c_void,
    _event: *mut c_void,
    window: *mut c_void,
    app: *mut c_void,
) {
    CLOSED.store(true, Ordering::Relaxed);
    if let Some((_, about)) = SAYS.as_ref()
        && let Err(error) = storage::save(KEPT[0], KEPT[1], about)
    {
        eprintln!("[waveycord] That the notice was closed is not kept: {error}");
    }
    if let Some(refresh) = REFRESH.get() {
        // SAFETY: the live window and app that a click comes with.
        unsafe { refresh(window, app) };
    }
}

unsafe extern "C" fn opens(
    _: *const c_void,
    _event: *mut c_void,
    _window: *mut c_void,
    _app: *mut c_void,
) {
    let Some(page) = broken::page() else { return };
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::thread::spawn(move || {
        let mut command = Command::new(opener);
        command
            .arg(page)
            .env_remove("LD_PRELOAD")
            .env_remove("DYLD_INSERT_LIBRARIES")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Err(error) = command.status() {
            eprintln!("[waveycord] No browser opened: {error}");
        }
    });
}
