//! Versions of Discord.
use std::{fmt, path::Path};

/// A version of Discord, like 2.0.102227.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub [u32; 3]);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let parts = text.split('.').map(|part| part.parse().ok());
        let parts = parts.collect::<Option<Vec<_>>>()?;
        parts.try_into().ok().map(Self)
    }

    /// That of the program at `path`, whose directory is named after it.
    pub fn of(path: &Path) -> Option<Self> {
        let mut names = path.iter().rev().filter_map(|name| name.to_str());
        names.find_map(|name| Self::parse(name.strip_prefix("phoenix-")?))
    }

    /// That of the Discord this is loaded into.
    pub fn running() -> Option<Self> {
        Self::of(&std::env::current_exe().ok()?)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, build] = self.0;
        write!(out, "{major}.{minor}.{build}")
    }
}
