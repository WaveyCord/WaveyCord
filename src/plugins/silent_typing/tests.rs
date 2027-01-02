use super::{button_look, decide, is_allowed_channel, settings::Settings, typing_channel};
use crate::api::http::Action;

#[test]
fn defaults_match_expected_behavior() {
    let settings = Settings::default();
    assert!(!settings.enabled);
    assert!(!settings.show_icon);
    assert!(settings.context_menu);
    assert!(settings.is_enabled);
    assert!(settings.show_typing_in.is_empty());
}

#[test]
fn matches_only_numeric_channel_typing_paths() {
    assert_eq!(typing_channel("/channels/123456/typing"), Some("123456"));
    assert_eq!(
        typing_channel("/channels/123456/typing?foo=bar"),
        Some("123456")
    );
    for path in [
        "/channels/123456/messages",
        "/channels/123456/typing/extra",
        "/channels/123456/typing2",
        "/channels/@me/typing",
        "/channels//typing",
        "/channels/123abc/typing",
        "/users/123456/typing",
    ] {
        assert_eq!(typing_channel(path), None, "{path}");
    }
}

#[test]
fn parses_allowlist_with_whitespace_trimming_and_exact_matching() {
    assert!(!is_allowed_channel("", "123"));
    assert!(!is_allowed_channel("  , , ", ""));
    assert!(is_allowed_channel("123, 456 ,789", "123"));
    assert!(is_allowed_channel("123, 456 ,789", "456"));
    assert!(is_allowed_channel("123, 456 ,789", "789"));
    assert!(!is_allowed_channel("123, 456 ,789", "45"));
    assert!(!is_allowed_channel("123, 456 ,789", "4560"));
}

#[test]
fn decide_returns_204_only_when_enabled_active_and_not_allowlisted() {
    let disabled = Settings::default();
    assert!(matches!(
        decide(&disabled, "POST", Some("/channels/123/typing")),
        Action::Pass
    ));

    let paused = Settings {
        enabled: true,
        is_enabled: false,
        ..Settings::default()
    };
    assert!(matches!(
        decide(&paused, "POST", Some("/channels/123/typing")),
        Action::Pass
    ));

    let active = Settings {
        enabled: true,
        show_typing_in: " 111 , 222 ".into(),
        ..Settings::default()
    };
    assert!(matches!(
        decide(&active, "GET", Some("/channels/123/typing")),
        Action::Pass
    ));
    assert!(matches!(
        decide(&active, "POST", Some("/channels/123/messages")),
        Action::Pass
    ));
    assert!(matches!(
        decide(&active, "POST", Some("/channels/222/typing")),
        Action::Pass
    ));
    assert!(matches!(decide(&active, "POST", None), Action::Pass));

    match decide(&active, "POST", Some("/channels/123/typing")) {
        Action::Answer(answer) => {
            assert_eq!(answer.status, 204);
            assert!(answer.kind.is_empty());
            assert!(answer.body.is_empty());
        }
        _ => panic!("expected 204 Answer"),
    }
}

#[test]
fn button_look_respects_enabled_show_icon_and_is_enabled() {
    let disabled = Settings::default();
    assert!(button_look(&disabled).is_none());

    let hidden = Settings {
        enabled: true,
        show_icon: false,
        ..Settings::default()
    };
    assert!(button_look(&hidden).is_none());

    let on = Settings {
        enabled: true,
        show_icon: true,
        is_enabled: true,
        ..Settings::default()
    };
    let look = button_look(&on).unwrap();
    assert_eq!(look.icon, "Keyboard");
    assert_eq!(look.label, "Disable Silent Typing");
    assert!(look.on);
    assert_eq!(look.status, None);

    let off = Settings {
        is_enabled: false,
        ..on
    };
    let look = button_look(&off).unwrap();
    assert_eq!(look.icon, "Keyboard");
    assert_eq!(look.label, "Enable Silent Typing");
    assert!(!look.on);
    assert_eq!(look.status, None);
}
