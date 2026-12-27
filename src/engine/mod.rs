//! WaveyCord's own view of the running program: what is mapped, what its
//! machine code refers to, and how to redirect it.
//!
//! Only Linux on x86-64 is supported. Elsewhere [`image::Image::loaded`] and
//! the functions of [`hook`] report so.
pub mod find;
mod frame;
pub mod hook;
pub mod image;
pub mod index;
pub mod kept;
pub mod patch;
pub mod trace;

use std::sync::{Arc, Mutex, PoisonError};

/// What this platform is told when it asks for something it has no engine for.
pub const UNSUPPORTED: &str = "not supported on this platform yet";

/// The running program, read once for all that is put into it. It takes much memory, so
/// [`done`] lets go of it.
static RUNNING: Mutex<Option<Arc<index::Index>>> = Mutex::new(None);

pub fn running() -> Result<Arc<index::Index>, String> {
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(index) = &*running {
        return Ok(index.clone());
    }
    let index = Arc::new(index::Index::new(image::Image::loaded()?)?);
    *running = Some(index.clone());
    Ok(index)
}

/// Puts `patches` in: by what they found in this build before, or else by looking for it,
/// in what `with` makes of Discord.
pub fn put(
    patches: &[&'static dyn patch::AnyPatch],
    with: impl for<'a> FnOnce(patch::Discord<'a>) -> patch::Discord<'a>,
) -> Result<(), String> {
    let version = patch::Version::running();
    let image = image::Image::loaded()?;
    let known = kept::load(&image).and_then(|found| patch::recall(patches, version, found));
    if let Some(installed) = known {
        return installed;
    }
    let index = running()?;
    let found = patch::install(patches, &with(patch::Discord::new(&index, version)))?;
    kept::save(&image, found);
    Ok(())
}

pub fn done() {
    *RUNNING.lock().unwrap_or_else(PoisonError::into_inner) = None;
}

/// The one item of `found`, which the error calls `what`.
pub fn one<T: Ord>(mut found: Vec<T>, what: &str) -> Result<T, String> {
    found.sort_unstable();
    found.dedup();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!("{what} not found")),
        count => Err(format!("{what} is ambiguous ({count} candidates)")),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        image::Image,
        index::Index,
        one,
        patch::{self, Discord, Version},
    };

    /// Against Discord's own binary: `WAVEYCORD_BINARY=... cargo test -- --ignored`.
    #[test]
    #[ignore = "needs WAVEYCORD_BINARY"]
    fn finds_everything_in_discord() {
        let path = std::env::var_os("WAVEYCORD_BINARY").expect("WAVEYCORD_BINARY");
        let index = Index::new(Image::open(path.as_ref()).unwrap()).unwrap();
        let discord = Discord::new(&index, Version::of(path.as_ref()));
        let missing = patch::check(&crate::patches(), &discord)
            .into_iter()
            .filter_map(|part| Some(format!("{}: {}", part.name, part.problem?)));
        assert_eq!(missing.collect::<Vec<_>>(), [""; 0]);
    }

    #[test]
    fn one_demands_exactly_one_distinct_item() {
        assert_eq!(one(vec![3, 3], "three"), Ok(3));
        assert_eq!(one(Vec::<u8>::new(), "x"), Err("x not found".into()));
        assert_eq!(
            one(vec![1, 2], "x"),
            Err("x is ambiguous (2 candidates)".into())
        );
    }
}
