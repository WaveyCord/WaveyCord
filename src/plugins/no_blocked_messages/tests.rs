use super::{
    patch::{Dropped, KIND_BLOCKED, KIND_IGNORED, extract_ids, should_hide_kind},
    settings::Settings,
};

#[test]
fn defaults_match_expected_behavior() {
    let settings = Settings::default();
    assert!(!settings.enabled);
    assert!(!settings.ignore_messages);
    assert!(settings.apply_to_ignored_users);
}

#[test]
fn hides_only_blocked_and_optionally_ignored_groups() {
    let disabled = Settings::default();
    assert!(!should_hide_kind(&disabled, KIND_BLOCKED));
    assert!(!should_hide_kind(&disabled, KIND_IGNORED));

    let both = Settings {
        enabled: true,
        ignore_messages: false,
        apply_to_ignored_users: true,
    };
    assert!(should_hide_kind(&both, KIND_BLOCKED));
    assert!(should_hide_kind(&both, KIND_IGNORED));
    // Suspended, spam, unlinked, collapsed deleted, and none stay visible.
    for other in [0, 3, 4, 5, 0xFF] {
        assert!(!should_hide_kind(&both, other), "kind {other}");
    }

    let blocked_only = Settings {
        enabled: true,
        ignore_messages: false,
        apply_to_ignored_users: false,
    };
    assert!(should_hide_kind(&blocked_only, KIND_BLOCKED));
    assert!(!should_hide_kind(&blocked_only, KIND_IGNORED));
    assert!(!should_hide_kind(&blocked_only, 5));
}

#[test]
fn extracts_message_and_author_ids_from_incoming_json() {
    let payload = br#"{"id":"123456789012345678","channel_id":"1","author":{"id":"987654321098765432","username":"x"}}"#;
    assert_eq!(
        extract_ids(payload),
        Some((123456789012345678, 987654321098765432))
    );
    assert_eq!(extract_ids(br#"{"id":"1"}"#), None);
    assert_eq!(extract_ids(br#"{"author":{"id":"not-a-number"}}"#), None);
    assert_eq!(extract_ids(b"not json"), None);
}

#[test]
fn dropped_ring_buffer_tracks_and_consumes_ids() {
    let mut dropped = Dropped::new();
    assert!(!dropped.take(0));
    dropped.push(0);
    assert!(!dropped.take(0));

    dropped.push(42);
    assert!(dropped.take(42));
    assert!(!dropped.take(42));

    for id in 1..=20 {
        dropped.push(id);
    }
    assert!(!dropped.take(1));
    assert!(dropped.take(20));
}
