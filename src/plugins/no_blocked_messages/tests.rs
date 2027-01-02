use super::{
    find::Held,
    patch::{
        Dropped, Group, KIND_BLOCKED, KIND_IGNORED, extract_ids, hide_group, should_hide_kind,
    },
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

#[test]
fn hide_group_clears_first_index_and_id_while_preserving_held_kind() {
    let both = Settings {
        enabled: true,
        ignore_messages: false,
        apply_to_ignored_users: true,
    };
    let mut blocked = Group {
        first_index: 3,
        group_id: 999,
        count: 2,
        kind: KIND_BLOCKED,
    };
    assert!(hide_group(&both, &mut blocked));
    assert_eq!(blocked.first_index, usize::MAX);
    assert_eq!(blocked.group_id, 0);
    assert_eq!(blocked.count, 2);
    assert_eq!(blocked.kind, KIND_BLOCKED);

    let mut ignored = Group {
        first_index: 5,
        group_id: 1234,
        count: 1,
        kind: KIND_IGNORED,
    };
    let blocked_only = Settings {
        enabled: true,
        ignore_messages: false,
        apply_to_ignored_users: false,
    };
    assert!(!hide_group(&blocked_only, &mut ignored));
    assert_eq!(ignored.first_index, 5);
    assert_eq!(ignored.group_id, 1234);

    assert!(hide_group(&both, &mut ignored));
    assert_eq!(ignored.first_index, usize::MAX);
    assert_eq!(ignored.group_id, 0);
    assert_eq!(ignored.kind, KIND_IGNORED);

    let mut normal = Group {
        first_index: 0,
        group_id: 77,
        count: 1,
        kind: 0xFF,
    };
    assert!(!hide_group(&both, &mut normal));
    assert_eq!(normal.first_index, 0);
    assert_eq!(normal.group_id, 77);
}

#[test]
fn held_patch_cache_format_rejects_legacy_single_address() {
    let legacy = serde_json::json!(0xec39c76usize);
    assert!(serde_json::from_value::<Held>(legacy).is_err());

    let current = Held {
        collapsed: 0xec39c76,
        item: 0xec62d4f,
    };
    let roundtrip: Held = serde_json::from_value(serde_json::to_value(current).unwrap()).unwrap();
    assert_eq!(roundtrip.collapsed, current.collapsed);
    assert_eq!(roundtrip.item, current.item);
}
