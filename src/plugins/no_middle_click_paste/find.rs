//! Locates the Linux primary-selection clipboard reader.
use crate::engine::{index::Index, one};

pub fn find(index: &Index) -> Result<usize, String> {
    one(
        index.users(b"X11: Failed to read from clipboard (primary)"),
        "primary selection paste",
    )
}
