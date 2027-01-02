//! Puts lists of patches in, or only tries them.
use super::{AnyPatch, Discord, Ready, Version};
use crate::engine::kept::Found;
use serde_json::Value;

/// Looks at what `patches` need, all at once, and puts in those that fit. Only one that is
/// required fails the others. Gives what they found.
pub fn install(patches: &[&'static dyn AnyPatch], discord: &Discord) -> Result<Found, String> {
    install_with(patches, discord, Found::new())
}

/// Like [`install`], recalling any valid entries from `preloaded` and scanning only what is
/// missing or fails to recall.
pub fn install_with(
    patches: &[&'static dyn AnyPatch],
    discord: &Discord,
    mut preloaded: Found,
) -> Result<Found, String> {
    let wanted = wanted(patches, discord.version);
    let mut resolved = Vec::with_capacity(wanted.len());
    let mut to_scan = Vec::new();
    for (slot, patch) in wanted.iter().enumerate() {
        let recalled = preloaded
            .remove(patch.name())
            .and_then(Result::ok)
            .and_then(|value| {
                let ready = patch.recall(value.clone()).ok()?;
                Some((Ok(ready), Ok(value)))
            });
        if recalled.is_none() {
            to_scan.push((slot, *patch));
        }
        resolved.push(recalled);
    }
    if !to_scan.is_empty() {
        let pending = to_scan.iter().map(|(_, patch)| *patch).collect::<Vec<_>>();
        let scanned = scan(&pending, discord);
        for ((slot, _), look) in to_scan.into_iter().zip(scanned) {
            resolved[slot] = Some(match look {
                Ok((ready, kept)) => (Ok(ready), Ok(kept)),
                Err(error) => (Err(error.clone()), Err(error)),
            });
        }
    }
    let mut found = Found::new();
    let mut looks = Vec::with_capacity(wanted.len());
    for (patch, entry) in wanted.iter().zip(resolved) {
        let (ready, kept) = entry.expect("every wanted patch was recalled or scanned");
        found.insert(patch.name().to_owned(), kept);
        looks.push(ready);
    }
    put(&wanted, looks)?;
    Ok(found)
}

/// Looks up what every patch for this version needs in parallel without installing hooks.
pub fn export(patches: &[&'static dyn AnyPatch], discord: &Discord) -> Found {
    let matching = patches
        .iter()
        .copied()
        .filter(|patch| patch.is_for(discord.version))
        .collect::<Vec<_>>();
    let looks = scan(&matching, discord);
    matching
        .into_iter()
        .zip(looks)
        .map(|(patch, look)| (patch.name().to_owned(), look.map(|(_, kept)| kept)))
        .collect()
}

fn scan(
    patches: &[&'static dyn AnyPatch],
    discord: &Discord,
) -> Vec<Result<(Ready, Value), String>> {
    std::thread::scope(|scope| {
        let looks = patches
            .iter()
            .map(|patch| scope.spawn(|| patch.look(discord)))
            .collect::<Vec<_>>();
        looks
            .into_iter()
            .map(|look| {
                look.join()
                    .unwrap_or_else(|_| Err("looking for it panicked".into()))
            })
            .collect()
    })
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
