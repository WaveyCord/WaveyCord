use super::{
    patch::{KIND_NONE, KIND_SPAMMER, PATCH, ready, should_unhide},
    settings::Settings,
};

#[test]
fn settings_default_and_round_trip() {
    let defaults = Settings::default();
    assert!(!defaults.enabled);

    let from_empty: Settings = serde_json::from_str("{}").unwrap();
    assert!(!from_empty.enabled);

    let enabled = Settings { enabled: true };
    let json = serde_json::to_string(&enabled).unwrap();
    let decoded: Settings = serde_json::from_str(&json).unwrap();
    assert!(decoded.enabled);
}

#[test]
fn unhides_only_spammer_groups_when_enabled() {
    assert!(should_unhide(true, KIND_SPAMMER));
    assert!(!should_unhide(false, KIND_SPAMMER));

    for other in [0, 1, 2, 4, 5, KIND_NONE] {
        assert!(!should_unhide(true, other), "enabled kind {other}");
        assert!(!should_unhide(false, other), "disabled kind {other}");
    }
}

#[test]
fn patch_metadata() {
    assert_eq!(PATCH.name, "Likely spammer messages");
    assert_eq!(PATCH.replacement.len(), 1);
    assert!(!ready());
}
