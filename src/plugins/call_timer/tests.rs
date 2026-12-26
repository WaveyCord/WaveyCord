use super::{
    call::{Call, moved},
    format::duration,
};

#[test]
fn durations_have_only_the_parts_they_need() {
    const LONG: u64 = 30 * 86400 + 23 * 3600 + 42;
    for (seconds, stopwatch, human) in [
        (0, "00:00", "0s"),
        (65, "01:05", "1m 5s"),
        (3600, "01:00:00", "1h 0m 0s"),
        (LONG, "30d 23:00:42", "30d 23h 0m 42s"),
    ] {
        assert_eq!(duration(seconds, false), stopwatch);
        assert_eq!(duration(seconds, true), human);
    }
}

#[test]
fn another_channel_starts_over() {
    let call = |channel: Option<&str>, since, drawn| Call {
        channel: channel.map(str::to_owned),
        since,
        drawn,
    };
    let start = moved(None, "1", 5000);
    assert_eq!(start, call(Some("1"), 5000, 5000));
    assert_eq!(moved(Some(start.clone()), "1", 9000), start);
    assert_eq!(moved(Some(start), "2", 9000), call(Some("2"), 9000, 9000));
    // The panel may be there before Discord's server tells of the channel.
    let early = call(None, 5000, 6000);
    assert_eq!(moved(Some(early.clone()), "1", 7000).since, 5000);
    // Unless that was for a call that has ended.
    assert_eq!(moved(Some(early), "1", 60000).since, 60000);
}
