use super::{apply, button_look, settings::Settings};
use crate::api::send;
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn defaults_match_expected_behavior() {
    let settings = Settings::default();
    assert!(!settings.enabled);
    assert!(!settings.persist_state);
    assert!(settings.auto_disable);
}

#[test]
fn sets_suppress_notifications_and_auto_disables_by_default() {
    let settings = Settings {
        enabled: true,
        ..Settings::default()
    };
    let active = AtomicBool::new(true);
    let mut message = send::Message {
        content: "hello".into(),
        flags: 0,
    };

    apply(&settings, &active, &mut message);

    assert_eq!(message.content, "hello");
    assert_eq!(message.flags, send::SUPPRESS_NOTIFICATIONS);
    assert!(!active.load(Ordering::Acquire));
}

#[test]
fn keeps_toggle_active_when_auto_disable_is_off() {
    let settings = Settings {
        enabled: true,
        persist_state: false,
        auto_disable: false,
    };
    let active = AtomicBool::new(true);
    let mut message = send::Message {
        content: "hello".into(),
        flags: 1 << 2,
    };

    apply(&settings, &active, &mut message);

    assert_eq!(message.flags, (1 << 2) | send::SUPPRESS_NOTIFICATIONS);
    assert!(active.load(Ordering::Acquire));
}

#[test]
fn leaves_message_unchanged_when_disabled_or_inactive() {
    let disabled = Settings::default();
    let active = AtomicBool::new(true);
    let mut message = send::Message {
        content: "hello".into(),
        flags: 0,
    };
    apply(&disabled, &active, &mut message);
    assert_eq!(message.flags, 0);
    assert!(active.load(Ordering::Acquire));

    let enabled = Settings {
        enabled: true,
        ..Settings::default()
    };
    let inactive = AtomicBool::new(false);
    apply(&enabled, &inactive, &mut message);
    assert_eq!(message.flags, 0);
    assert!(!inactive.load(Ordering::Acquire));
}

#[test]
fn button_look_matches_state() {
    let disabled = Settings::default();
    assert!(button_look(&disabled, false).is_none());
    assert!(button_look(&disabled, true).is_none());

    let enabled = Settings {
        enabled: true,
        ..Settings::default()
    };
    let off = button_look(&enabled, false).unwrap();
    assert_eq!(off.icon, "BellSlash");
    assert_eq!(off.label, "Enable Silent Message");
    assert!(!off.on);
    assert_eq!(off.status, None);

    let on = button_look(&enabled, true).unwrap();
    assert_eq!(on.icon, "BellZ");
    assert_eq!(on.label, "Disable Silent Message");
    assert!(on.on);
    assert_eq!(on.status, None);
}
