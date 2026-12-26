//! Describes a change to Discord as an entry in a list: what to `find`, and what to put in
//! place of what `matches`.
//!
//! ```ignore
//! pub static PATCH: Patch<Mobile> = Patch {
//!     name: "Phones in any color",
//!     plugins: &["PlatformIndicators"],
//!     find: |discord| mobile::find(discord.index),
//!     replacement: &[function(|found| found.online, &ONLINE, online_detour)],
//!     ..Patch::BASE
//! };
//! ```
//!
//! What only fits some versions of Discord says so with `min_version` and `max_version`.
//! Where two versions need different patches, there are two with the same name.
mod discord;
mod function;
mod install;
#[cfg(test)]
mod tests;
mod version;

use super::{find::arguments, hook, index::Index};
pub use discord::Discord;
use function::Slot;
pub use function::{Argument, Function};
pub use install::{Fit, check, install};
use std::sync::OnceLock;
pub use version::Version;

pub struct Patch<T: 'static> {
    pub name: &'static str,
    /// The plugins that go without if it does not fit.
    pub plugins: &'static [&'static str],
    /// Whether nothing at all works without.
    pub required: bool,
    /// The first and the last version that it is for, if not all.
    pub min_version: Option<Version>,
    pub max_version: Option<Version>,
    /// Whether it is wanted, as Discord starts.
    pub predicate: fn() -> bool,
    pub find: fn(&Discord) -> Result<T, String>,
    pub replacement: &'static [Replacement<T>],
    /// Keeps what else was found, right before the replacements go in.
    pub ready: fn(T) -> Result<(), String>,
}

impl<T> Patch<T> {
    /// What a patch is unless it says otherwise.
    pub const BASE: Self = Self {
        name: "",
        plugins: &[],
        required: false,
        min_version: None,
        max_version: None,
        predicate: || true,
        find: |_| Err("nothing says how to find it".into()),
        replacement: &[],
        ready: |_| Ok(()),
    };
}

/// One change of a patch, by what `matches` in what the patch has found.
pub struct Replacement<T> {
    matches: fn(&T) -> usize,
    with: With<T>,
}

enum With<T> {
    Function(*const (), &'static dyn Slot),
    Call(*const (), &'static dyn Slot),
    Nothing(&'static dyn Slot),
    Byte(fn(&T) -> [u8; 2]),
}

/// A change that is known to fit, by its address.
enum Change {
    Function(usize, usize, &'static dyn Slot),
    Call(usize, usize, &'static dyn Slot),
    Nothing(usize, &'static dyn Slot),
    Byte(usize, [u8; 2]),
}

// SAFETY: the pointers are to functions.
unsafe impl<T> Sync for Replacement<T> {}

/// Has every call of the function that `matches` run `replace`. The original is kept.
pub const fn function<T, F: Function>(
    matches: fn(&T) -> usize,
    original: &'static OnceLock<F>,
    replace: F,
) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Function(address(replace), original),
    }
}

/// Has the one call that `matches` run `replace`. What it called is kept.
pub const fn call<T, F: Function>(
    matches: fn(&T) -> usize,
    original: &'static OnceLock<F>,
    replace: F,
) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Call(address(replace), original),
    }
}

/// Changes nothing, and keeps the function that `matches`, to call it.
pub const fn keep<T, F: Function>(
    matches: fn(&T) -> usize,
    original: &'static OnceLock<F>,
) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Nothing(original),
    }
}

/// Has the byte that `matches` be another one: what it is, and what it becomes.
pub const fn byte<T>(matches: fn(&T) -> usize, replace: fn(&T) -> [u8; 2]) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Byte(replace),
    }
}

const fn address<F: Function>(function: F) -> *const () {
    union Same<F: Copy> {
        function: F,
        address: *const (),
    }
    const { assert!(size_of::<F>() == size_of::<*const ()>()) }
    // SAFETY: only functions are a `Function`, and they are as large.
    unsafe { Same { function }.address }
}

/// Puts a patch in, once it is known to fit.
pub type Ready = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// A patch, whatever it finds.
pub trait AnyPatch: Sync {
    fn name(&self) -> &'static str;
    fn plugins(&self) -> &'static [&'static str];
    fn required(&self) -> bool;
    fn wanted(&self) -> bool;
    /// Whether it is for this version of Discord. An unknown one is taken for the newest.
    fn is_for(&self, version: Option<Version>) -> bool;
    /// Looks whether all of it fits, without changing anything.
    fn look(&'static self, discord: &Discord) -> Result<Ready, String>;
}

impl<T: Send> AnyPatch for Patch<T> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn plugins(&self) -> &'static [&'static str] {
        self.plugins
    }

    fn required(&self) -> bool {
        self.required
    }

    fn wanted(&self) -> bool {
        (self.predicate)()
    }

    fn is_for(&self, version: Option<Version>) -> bool {
        let Some(version) = version else {
            return self.max_version.is_none();
        };
        self.min_version.is_none_or(|min| min <= version)
            && self.max_version.is_none_or(|max| version <= max)
    }

    fn look(&'static self, discord: &Discord) -> Result<Ready, String> {
        let found = (self.find)(discord)?;
        let changes = self.replacement.iter().map(|one| one.look(&found, discord));
        let changes = changes.collect::<Result<Vec<_>, _>>()?;
        Ok(Box::new(move || {
            (self.ready)(found)?;
            // SAFETY: the patch has found what each is for, and patches go in before
            // Discord's threads start.
            changes
                .into_iter()
                .try_for_each(|change| unsafe { change.put() })
        }))
    }
}

impl<T> Replacement<T> {
    fn look(&self, found: &T, discord: &Discord) -> Result<Change, String> {
        let at = (self.matches)(found);
        Ok(match self.with {
            With::Function(detour, slot) => {
                passes(discord.index, at, slot)?;
                Change::Function(at, detour as usize, slot)
            }
            With::Call(detour, slot) => {
                let call = discord.index.instruction(at);
                let called = call.and_then(|one| discord.index.callee(&one));
                let called = called.ok_or("a call to replace calls nothing known")?;
                passes(discord.index, called, slot)?;
                Change::Call(at, detour as usize, slot)
            }
            With::Nothing(slot) => Change::Nothing(at, slot),
            With::Byte(replace) => Change::Byte(at, replace(found)),
        })
    }
}

/// Whether a detour gives the original all that Discord gives it. What it does not pass
/// on, the original would read as whatever was there before.
fn passes(index: &Index, function: usize, slot: &dyn Slot) -> Result<(), String> {
    let (takes, passed) = (arguments::on_stack(index, function), slot.on_stack());
    if takes > passed {
        return Err(format!(
            "would crash: {function:#x} takes {takes} arguments off the stack, not {passed}"
        ));
    }
    Ok(())
}

impl Change {
    /// # Safety
    /// This is for what is there, and Discord's threads have not started.
    unsafe fn put(self) -> Result<(), String> {
        // SAFETY: as for this function.
        unsafe {
            match self {
                Self::Function(at, detour, slot) => slot.keep(hook::entry(at, detour)?),
                Self::Call(site, detour, slot) => slot.keep(hook::call(site, detour)?),
                Self::Nothing(at, slot) => slot.keep(at),
                Self::Byte(at, [from, to]) => hook::byte(at, from, to)?,
            }
        }
        Ok(())
    }
}
