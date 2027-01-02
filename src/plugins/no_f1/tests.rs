use super::{
    find::{Keybinds, is_help_combos},
    patch::{PATCH, ready},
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
fn keybinds_round_trip_through_json() {
    let expected = Keybinds {
        runtime: 0x1ce6_bae8,
        display: 0x1d0e_e848,
    };
    let json = serde_json::to_string(&expected).unwrap();
    let decoded: Keybinds = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, expected);
}

#[test]
fn matches_exact_help_combo_pair() {
    assert!(is_help_combos(b"mod+shift+h", b"f1"));
    assert!(!is_help_combos(b"f1", b"mod+shift+h"));
    assert!(!is_help_combos(b"mod+shift+h", b"f2"));
    assert!(!is_help_combos(b"ctrl+h", b"f1"));
}

#[test]
fn patch_metadata_and_ready_state() {
    assert_eq!(PATCH.name, "F1 help keybind");
    assert_eq!(PATCH.replacement.len(), 2);
    assert!(ready());
}
