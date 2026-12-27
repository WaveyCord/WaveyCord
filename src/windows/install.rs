//! Windows, where a shortcut of our own is still to be written.
use std::io;

pub fn install(_remove: bool) -> io::Result<()> {
    Err(super::unwritten("a shortcut"))
}
