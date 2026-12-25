//! How far each plugin is, read off the table in STATUS.md.

const TABLE: &str = include_str!("../../STATUS.md");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Works,
    Partly,
    /// It failed, and the fix has not been tried yet.
    Fixed,
    NotTried,
    Broken,
}

impl Status {
    pub const ALL: [Self; 5] = [
        Self::Works,
        Self::Partly,
        Self::Fixed,
        Self::NotTried,
        Self::Broken,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Works => "Working",
            Self::Partly => "Partly working",
            Self::Fixed => "Fixed, to try again",
            Self::NotTried => "Not tried yet",
            Self::Broken => "Broken",
        }
    }

    /// What its cell in the table starts with.
    fn mark(self) -> &'static str {
        match self {
            Self::Works => "✅",
            Self::Partly => "🟡",
            Self::Fixed => "🔧",
            Self::NotTried => "⬜",
            Self::Broken => "❌",
        }
    }
}

/// The status of the plugin `name`, if the table has one.
pub fn of(name: &str) -> Option<Status> {
    let cells = TABLE.lines().find_map(|line| {
        let mut cells = line.strip_prefix('|')?.split('|').map(str::trim);
        (cells.next() == Some(name)).then_some(cells)
    });
    let status = cells?.next()?;
    Status::ALL
        .into_iter()
        .find(|known| status.starts_with(known.mark()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_is_read_off_the_table() {
        assert_eq!(of("CoreUtils"), Some(Status::Works));
        assert_eq!(of("Plugin"), None);
        assert_eq!(of("NoSuchPlugin"), None);
    }
}
