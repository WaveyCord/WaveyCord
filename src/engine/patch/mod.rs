//! Describes a change to Discord as an entry in a list: what to `find`, and what to put in
//! place of what `matches`.
//!
//! ```ignore
//! pub static PATCH: Patch<Mobile> = Patch {
//!     name: "Phones in any color",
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

use super::{Error, find::arguments, hook, index::Index};
pub use discord::Discord;
pub use function::{Argument, Function, Symbol, fn_at};
use function::{FunctionSlot, Slot};
pub use install::{Fit, check, export, install, install_with, recall};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
pub use version::Version;

pub struct Patch<T: 'static> {
    pub name: &'static str,
    /// Whether WaveyCord's own pages use it too, and so every plugin.
    pub shared: bool,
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
        shared: false,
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
    OptionalFunction(fn(&T) -> Option<usize>, *const (), &'static dyn Slot),
    Call(*const (), &'static dyn Slot),
    Nothing(&'static dyn Slot),
    OptionalNothing(fn(&T) -> Option<usize>, &'static dyn Slot),
    Byte(fn(&T) -> [u8; 2]),
}

/// A change that is known to fit, by its address.
enum Change {
    Function(usize, usize, &'static dyn Slot),
    Call(usize, usize, &'static dyn Slot),
    Nothing(usize, &'static dyn Slot),
    Byte(usize, [u8; 2]),
    Skip,
}

// SAFETY: the pointers are to functions.
unsafe impl<T> Sync for Replacement<T> {}

/// Has every call of the function that `matches` run `replace`. The original is kept.
pub const fn function<T, F: Function, S: FunctionSlot<F>>(
    matches: fn(&T) -> usize,
    original: &'static S,
    replace: F,
) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Function(address(replace), original),
    }
}

/// Like [`function`], when a target only exists on some builds.
pub const fn optional_function<T, F: Function, S: FunctionSlot<F>>(
    matches: fn(&T) -> Option<usize>,
    original: &'static S,
    replace: F,
) -> Replacement<T> {
    Replacement {
        matches: |_| 0,
        with: With::OptionalFunction(matches, address(replace), original),
    }
}

/// Has the one call that `matches` run `replace`. What it called is kept.
pub const fn call<T, F: Function, S: FunctionSlot<F>>(
    matches: fn(&T) -> usize,
    original: &'static S,
    replace: F,
) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Call(address(replace), original),
    }
}

/// Changes nothing, and keeps the function that `matches`, to call it.
pub const fn keep<T, F: Function, S: FunctionSlot<F>>(
    matches: fn(&T) -> usize,
    original: &'static S,
) -> Replacement<T> {
    Replacement {
        matches,
        with: With::Nothing(original),
    }
}

/// Like [`keep`], when a target or ABI variant only exists on some builds.
pub const fn optional_keep<T, F: Function, S: FunctionSlot<F>>(
    matches: fn(&T) -> Option<usize>,
    original: &'static S,
) -> Replacement<T> {
    Replacement {
        matches: |_| 0,
        with: With::OptionalNothing(matches, original),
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
    fn shared(&self) -> bool;
    fn required(&self) -> bool;
    fn wanted(&self) -> bool;
    /// Whether it is for this version of Discord. An unknown one is taken for the newest.
    fn is_for(&self, version: Option<Version>) -> bool;
    /// Looks whether all of it fits, without changing anything. Gives what it found, too.
    fn look(&'static self, discord: &Discord) -> Result<(Ready, Value), String>;
    /// The same for what it `found` in this build before.
    fn recall(&'static self, found: Value) -> Result<Ready, String>;
}

impl<T: Send + Serialize + DeserializeOwned> AnyPatch for Patch<T> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn shared(&self) -> bool {
        self.shared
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

    fn look(&'static self, discord: &Discord) -> Result<(Ready, Value), String> {
        let found = (self.find)(discord)?;
        for one in self.replacement {
            one.fits(&found, discord)?;
        }
        let kept = serde_json::to_value(&found).map_err(|error| error.to_string())?;
        Ok((self.with(found), kept))
    }

    fn recall(&'static self, found: Value) -> Result<Ready, String> {
        let found = serde_json::from_value(found).map_err(|error| error.to_string())?;
        Ok(self.with(found))
    }
}

impl<T: Send> Patch<T> {
    fn with(&'static self, found: T) -> Ready {
        let changes = self.replacement.iter().map(|one| one.change(&found));
        let changes = changes.collect::<Vec<_>>();
        Box::new(move || {
            (self.ready)(found)?;
            // SAFETY: the patch has found what each is for, and patches go in before
            // Discord's threads start.
            changes
                .into_iter()
                .try_for_each(|change| unsafe { change.put() })
        })
    }
}

impl<T> Replacement<T> {
    /// Whether what it is for takes what it does with it.
    fn fits(&self, found: &T, discord: &Discord) -> Result<(), String> {
        let at = (self.matches)(found);
        match self.with {
            With::Function(_, slot) => passes(discord.index, at, slot),
            With::OptionalFunction(pick, _, slot) => match pick(found) {
                Some(at) => passes(discord.index, at, slot),
                None => Ok(()),
            },
            With::Call(_, slot) => {
                let call = discord.index.instruction(at);
                let called = call.and_then(|one| discord.index.callee(&one));
                let called = called.ok_or("a call to replace calls nothing known")?;
                passes(discord.index, called, slot)
            }
            With::Nothing(slot) => passes(discord.index, at, slot),
            With::OptionalNothing(pick, slot) => match pick(found) {
                Some(at) => passes(discord.index, at, slot),
                None => Ok(()),
            },
            With::Byte(_) => Ok(()),
        }
    }

    fn change(&self, found: &T) -> Change {
        let at = (self.matches)(found);
        match self.with {
            With::Function(detour, slot) => Change::Function(at, detour as usize, slot),
            With::OptionalFunction(pick, detour, slot) => match pick(found) {
                Some(at) => Change::Function(at, detour as usize, slot),
                None => Change::Skip,
            },
            With::Call(detour, slot) => Change::Call(at, detour as usize, slot),
            With::Nothing(slot) => Change::Nothing(at, slot),
            With::OptionalNothing(pick, slot) => match pick(found) {
                Some(at) => Change::Nothing(at, slot),
                None => Change::Skip,
            },
            With::Byte(replace) => Change::Byte(at, replace(found)),
        }
    }
}

/// Whether a detour or kept call gives the target all stack arguments it reads.
fn passes(index: &Index, function: usize, slot: &dyn Slot) -> Result<(), String> {
    let (takes, passed) = (arguments::on_stack(index, function), slot.on_stack());
    if takes > passed {
        return Err(Error::AbiMismatch {
            what: format!("{function:#x}"),
            expected: format!("{takes} stack argument(s)"),
            actual: format!("{passed} stack argument(s)"),
        }
        .into());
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
                Self::Skip => {}
            }
        }
        Ok(())
    }
}
