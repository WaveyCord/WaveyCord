//! Puts lists of patches in, or only tries them.
use super::{AnyPatch, Discord};

/// Looks at what `patches` need, all at once, and puts in those that fit. Only one that is
/// required fails the others.
pub fn install(patches: &[&'static dyn AnyPatch], discord: &Discord) -> Result<(), String> {
    let wanted = patches
        .iter()
        .filter(|patch| patch.is_for(discord.version) && patch.wanted())
        .collect::<Vec<_>>();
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
