//! Windows, where starting Discord with the library is still to be written.
use std::{ffi::OsString, io};

pub fn launch(_args: impl Iterator<Item = OsString>) -> io::Result<()> {
    Err(super::unwritten("starting Discord"))
}
