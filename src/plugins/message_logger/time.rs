//! Tells when an edit was made.

/// A moment like `2026-12-25T17:32:13.67+00:00` as Discord has it in English, here:
/// `Friday, December 25, 2026 at 5:32 PM`.
pub(super) fn when(moment: &str) -> Option<String> {
    let seconds = seconds(moment)?;
    // SAFETY: plain numbers, for which nothing is a value too.
    let mut here = unsafe { std::mem::zeroed::<libc::tm>() };
    // SAFETY: both are live, and it keeps neither.
    if unsafe { libc::localtime_r(&raw const seconds, &raw mut here) }.is_null() {
        return None;
    }
    said(&here)
}

pub(super) fn said(here: &libc::tm) -> Option<String> {
    const DAYS: [&str; 7] = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let day = DAYS.get(usize::try_from(here.tm_wday).ok()?)?;
    let month = MONTHS.get(usize::try_from(here.tm_mon).ok()?)?;
    let hour = (here.tm_hour + 11) % 12 + 1;
    let half = if here.tm_hour < 12 { "AM" } else { "PM" };
    Some(format!(
        "{day}, {month} {}, {} at {hour}:{:02} {half}",
        here.tm_mday,
        here.tm_year + 1900,
        here.tm_min
    ))
}

/// The seconds since 1970 of a moment in UTC, which all of Discord's are.
pub(super) fn seconds(moment: &str) -> Option<i64> {
    let part = |from: usize, to: usize| moment.get(from..to)?.parse::<i64>().ok();
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let (hour, minute, second) = (part(11, 13)?, part(14, 16)?, part(17, 19)?);
    // Years start in March here, so a leap day is the last of one.
    let year = if month > 2 { year } else { year - 1 };
    let days = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days = days + 365 * year + year / 4 - year / 100 + year / 400 - 719_468;
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}
