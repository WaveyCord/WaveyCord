//! Windows, where Discord's updates are not looked out for yet.
use std::{io, path::Path};

pub fn prepare(_binary: &Path) -> io::Result<()> {
    Err(super::unwritten("trying an update before it starts"))
}

pub fn watch() -> io::Result<()> {
    Err(super::unwritten("looking out for updates"))
}

/// There is nothing to stop.
pub fn stop() -> io::Result<()> {
    Ok(())
}
