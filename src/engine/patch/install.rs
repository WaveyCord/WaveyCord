//! Puts lists of patches in, or only tries them.
use super::{AnyPatch, Discord, Ready, Version};
use crate::engine::kept::Found;

/// Looks at what `patches` need, all at once, and puts in those that fit. Only one that is
/// required fails the others. Gives what they found.
pub fn install(patches: &[&'static dyn AnyPatch], discord: &Discord) -> Result<Found, String> {
    let wanted = wanted(patches, discord.version);
    let looks = std::thread::scope(|scope| {
        let looks = wanted
            .iter()
            .map(|patch| scope.spawn(|| patch.look(discord)))
            .collect::<Vec<_>>();
        looks
            .into_iter()
            .map(|look| {
                look.join()
                    .unwrap_or_else(|_| Err("looking for it panicked".into()))
            })
            .collect::<Vec<_>>()
    });
    let mut found = Found::new();
    let looks = wanted.iter().zip(looks).map(|(patch, look)| {
        let (ready, kept) = match look {
            Ok((ready, kept)) => (Ok(ready), Ok(kept)),
            Err(error) => (Err(error.clone()), Err(error)),
        };
        found.insert(patch.name().to_owned(), kept);
        ready
    });
    let looks = looks.collect();
    put(&wanted, looks)?;
    Ok(found)
}

/// Puts in what of `patches` fits by what they `found` in this build before. It is not for
/// them if there is one that was not looked at.
pub fn recall(
    patches: &[&'static dyn AnyPatch],
    version: Option<Version>,
    mut found: Found,
) -> Option<Result<(), String>> {
    let wanted = wanted(patches, version);
    let looks = wanted.iter().map(|patch| {
        Some(match found.remove(patch.name())? {
            Ok(kept) => Ok(patch.recall(kept).ok()?),
            Err(error) => Err(error),
        })
    });
    let looks = looks.collect::<Option<Vec<_>>>()?;
    Some(put(&wanted, looks))
}

fn wanted(
    patches: &[&'static dyn AnyPatch],
    version: Option<Version>,
) -> Vec<&'static dyn AnyPatch> {
    let wanted = patches.iter().copied();
    wanted
        .filter(|patch| patch.is_for(version) && patch.wanted())
        .collect()
}

fn put(wanted: &[&'static dyn AnyPatch], looks: Vec<Result<Ready, String>>) -> Result<(), String> {
    for (patch, look) in wanted.iter().zip(&looks) {
        if let (true, Err(error)) = (patch.required(), look) {
            return Err(format!("{}: {error}", patch.name()));
        }
    }
    for (patch, look) in wanted.iter().zip(looks) {
        if let Err(error) = look.and_then(|ready| ready()) {
            let name = patch.name();
            crate::broken::unfit(name);
            eprintln!("[waveycord] {name} unavailable on this build: {error}");
        }
    }
    Ok(())
}

/// What a version of Discord does to the patches of one name.
pub struct Fit {
    pub name: &'static str,
    pub shared: bool,
    pub problem: Option<String>,
}

/// Tries `patches` without putting any in.
pub fn check(patches: &[&'static dyn AnyPatch], discord: &Discord) -> Vec<Fit> {
    let mut names = patches.iter().map(|patch| patch.name()).collect::<Vec<_>>();
    names.dedup();
    let fit = |name| {
        let named = || patches.iter().filter(move |patch| patch.name() == name);
        let mut fitting = named().filter(|patch| patch.is_for(discord.version));
        let problem = match fitting.next() {
            Some(patch) => {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| patch.look(discord).err()))
                    .unwrap_or_else(|_| Some("looking for it panicked".into()))
            }
            None => Some("there is no patch for this version".into()),
        };
        Fit {
            name,
            shared: named().any(|patch| patch.shared()),
            problem,
        }
    };
    names.into_iter().map(fit).collect()
}
