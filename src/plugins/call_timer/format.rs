//! How long a call has been going, in words.

/// `seconds` as a stopwatch has them, or with a letter after each number.
pub(super) fn duration(seconds: u64, human: bool) -> String {
    let (days, hours) = (seconds / 86400, seconds % 86400 / 3600);
    let (minutes, seconds) = (seconds % 3600 / 60, seconds % 60);
    let part = |number: u64, unit: &str| {
        if human {
            format!("{number}{unit}")
        } else {
            format!("{number:02}")
        }
    };
    let between = if human { " " } else { ":" };
    let mut all = String::new();
    if days > 0 {
        all += &format!("{days}d ");
    }
    if hours > 0 || !all.is_empty() {
        all += &part(hours, "h");
        all += between;
    }
    if minutes > 0 || !all.is_empty() || !human {
        all += &part(minutes, "m");
        all += between;
    }
    all + &part(seconds, "s")
}
