//! Tells when an edit was made.

/// A moment like `2026-12-25T17:32:13.67+00:00` as Discord has it in English, here:
/// `Friday, December 25, 2026 at 5:32 PM`.
pub(super) fn when(moment: &str) -> Option<String> {
    said(&here(seconds(moment)?)?)
}

/// A moment as Discord has it next to a name: `Today at 5:32 PM`, or `12/25/2026 5:32 PM`.
pub(super) fn short(moment: &str) -> Option<String> {
    let then = here(seconds(moment)?)?;
    // SAFETY: it may be given nothing to write to.
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    Some(near(&then, &here(now)?, &here(now - 86_400)?))
}

pub(super) fn near(then: &libc::tm, today: &libc::tm, yesterday: &libc::tm) -> String {
    let of = |day: &libc::tm| (day.tm_year, day.tm_yday) == (then.tm_year, then.tm_yday);
    let clock = clock(then);
    if of(today) {
        return format!("Today at {clock}");
    }
    if of(yesterday) {
        return format!("Yesterday at {clock}");
    }
    let (month, day, year) = (then.tm_mon + 1, then.tm_mday, then.tm_year + 1900);
    format!("{month:02}/{day:02}/{year} {clock}")
}

fn clock(here: &libc::tm) -> String {
    let hour = (here.tm_hour + 11) % 12 + 1;
    let half = if here.tm_hour < 12 { "AM" } else { "PM" };
    format!("{hour}:{:02} {half}", here.tm_min)
}

/// A moment by this computer's clock.
fn here(seconds: i64) -> Option<libc::tm> {
    // SAFETY: plain numbers, for which nothing is a value too.
    let mut here = unsafe { std::mem::zeroed::<libc::tm>() };
    // SAFETY: both are live, and it keeps neither.
    #[cfg(not(target_os = "windows"))]
    let done = !unsafe { libc::localtime_r(&raw const seconds, &raw mut here) }.is_null();
    // Windows has it under another name, and takes the two the other way around.
    #[cfg(target_os = "windows")]
    let done = unsafe { libc::localtime_s(&raw mut here, &raw const seconds) } == 0;
    done.then_some(here)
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
    Some(format!(
        "{day}, {month} {}, {} at {}",
        here.tm_mday,
        here.tm_year + 1900,
        clock(here)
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
