use super::{patch::desired_state, settings::Settings};

#[test]
fn defaults_to_disabled() {
    assert!(!Settings::default().enabled);
}

#[test]
fn matches_current_user_guild_and_call_stream_keys() {
    let me = 123456789012345678;
    assert_eq!(
        desired_state("STREAM_CREATE", "guild:111:222:123456789012345678", me),
        Some(true)
    );
    assert_eq!(
        desired_state("STREAM_DELETE", "guild:111:222:123456789012345678", me),
        Some(false)
    );
    assert_eq!(
        desired_state("STREAM_CREATE", "call:222:123456789012345678", me),
        Some(true)
    );
    assert_eq!(
        desired_state("STREAM_DELETE", "call:222:123456789012345678", me),
        Some(false)
    );
    assert_eq!(
        desired_state("STREAM_CREATE", "123456789012345678", me),
        Some(true)
    );
}

#[test]
fn ignores_other_users_suffix_collisions_and_unrelated_events() {
    let me = 12345;
    assert_eq!(
        desired_state("STREAM_CREATE", "guild:111:222:99999", me),
        None
    );
    assert_eq!(desired_state("STREAM_DELETE", "call:222:912345", me), None);
    assert_eq!(
        desired_state("STREAM_UPDATE", "guild:111:222:12345", me),
        None
    );
    assert_eq!(
        desired_state("MESSAGE_CREATE", "guild:111:222:12345", me),
        None
    );
    assert_eq!(desired_state("STREAM_CREATE", "guild:111:222:0", 0), None);
    assert_eq!(desired_state("STREAM_CREATE", "", me), None);
}
