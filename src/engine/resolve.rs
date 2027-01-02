//! Resolves patch locations via local cache, remote offsets, or full binary scan.
use super::{
    Error,
    image::Image,
    kept::{self, Found},
    offsets,
    patch::{self, AnyPatch, Discord, Version},
    running,
};

/// Where patch addresses came from during a boot pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    LocalCache,
    RemoteOffsets,
    RemoteWithFallback,
    LocalScan,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::LocalCache => "local cache",
            Self::RemoteOffsets => "remote offsets.json",
            Self::RemoteWithFallback => "remote offsets.json with local scan fallback",
            Self::LocalScan => "local scan",
        }
    }
}

/// Resolves and installs `patches` for the currently running binary, falling back through
/// local cache -> remote `offsets.json` -> local binary scan.
pub fn put(
    patches: &[&'static dyn AnyPatch],
    with: impl for<'a> FnOnce(Discord<'a>) -> Discord<'a>,
) -> Result<Source, Error> {
    super::arch::require_supported()?;
    let version = Version::running();
    let image = Image::loaded().map_err(Error::from)?;

    if let Some(result) = try_local_cache(&image, patches, version) {
        result?;
        return Ok(Source::LocalCache);
    }

    if let Some(remote) = offsets::load(&image) {
        if let Some(result) = try_complete_remote(&image, patches, version, &remote) {
            result?;
            return Ok(Source::RemoteOffsets);
        }
        let index = running().map_err(Error::from)?;
        let discord = with(Discord::new(&index, version));
        let found = patch::install_with(patches, &discord, remote).map_err(Error::from)?;
        kept::save(&image, found);
        return Ok(Source::RemoteWithFallback);
    }

    let index = running().map_err(Error::from)?;
    let discord = with(Discord::new(&index, version));
    let found = patch::install(patches, &discord).map_err(Error::from)?;
    kept::save(&image, found);
    Ok(Source::LocalScan)
}

fn try_local_cache(
    image: &Image,
    patches: &[&'static dyn AnyPatch],
    version: Option<Version>,
) -> Option<Result<(), Error>> {
    let found = kept::load(image)?;
    let installed = patch::recall(patches, version, found)?;
    Some(installed.map_err(Error::from))
}

fn try_complete_remote(
    image: &Image,
    patches: &[&'static dyn AnyPatch],
    version: Option<Version>,
    remote: &Found,
) -> Option<Result<(), Error>> {
    let used = complete_subset(patches, version, remote)?;
    let installed = patch::recall(patches, version, used.clone())?;
    match installed {
        Ok(()) => {
            kept::save(image, used);
            Some(Ok(()))
        }
        Err(error) => Some(Err(Error::from(error))),
    }
}

/// Returns the subset of `remote` covering every wanted patch for `version`, or `None`
/// if any wanted patch is missing or recorded as failed.
fn complete_subset(
    patches: &[&'static dyn AnyPatch],
    version: Option<Version>,
    remote: &Found,
) -> Option<Found> {
    let wanted: Vec<_> = patches
        .iter()
        .copied()
        .filter(|patch| patch.is_for(version) && patch.wanted())
        .collect();
    let complete = wanted
        .iter()
        .all(|patch| matches!(remote.get(patch.name()), Some(Ok(_))));
    if !complete {
        return None;
    }
    let used = wanted
        .iter()
        .filter_map(|patch| {
            let entry = remote.get(patch.name())?.clone();
            Some((patch.name().to_owned(), entry))
        })
        .collect();
    Some(used)
}
