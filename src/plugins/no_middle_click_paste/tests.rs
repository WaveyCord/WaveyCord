use super::{
    patch::{NONE, PATCH, ready, suppress},
    settings::Settings,
};

#[test]
fn defaults_are_disabled() {
    let settings = Settings::default();
    assert!(!settings.enabled);
    let decoded: Settings = serde_json::from_str("{}").unwrap();
    assert!(!decoded.enabled);
}

#[test]
fn suppress_writes_none_only_when_enabled_and_non_null() {
    let mut slot = 0x1234_u64;
    assert!(!suppress(&raw mut slot, false));
    assert_eq!(slot, 0x1234);

    assert!(!suppress(std::ptr::null_mut(), true));

    assert!(suppress(&raw mut slot, true));
    assert_eq!(slot, NONE);
    assert_eq!(NONE, u64::MAX);
}

#[test]
fn patch_metadata_and_initial_ready_state() {
    assert_eq!(PATCH.name, "Linux primary selection paste");
    assert_eq!(PATCH.replacement.len(), 1);
    assert!(!ready());
}
