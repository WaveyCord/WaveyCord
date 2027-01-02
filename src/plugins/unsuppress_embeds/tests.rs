use super::{
    EMBED_SUPPRESSED, ICON_INVISIBLE, ICON_VISIBLE, has_snapshot_embeds, menu_item,
    settings::Settings, toggled_flags,
};
use serde_json::json;

#[test]
fn defaults_are_disabled() {
    assert!(!Settings::default().enabled);
}

#[test]
fn toggled_flags_flips_only_embed_suppressed_bit() {
    let other = 1 << 12;
    assert_eq!(toggled_flags(0), EMBED_SUPPRESSED);
    assert_eq!(toggled_flags(EMBED_SUPPRESSED), 0);
    assert_eq!(toggled_flags(other), other | EMBED_SUPPRESSED);
    assert_eq!(toggled_flags(other | EMBED_SUPPRESSED), other);
}

#[test]
fn detects_embeds_in_message_snapshots() {
    assert!(!has_snapshot_embeds(&json!({})));
    assert!(!has_snapshot_embeds(&json!({ "message_snapshots": [] })));
    assert!(!has_snapshot_embeds(&json!({
        "message_snapshots": [{ "message": { "embeds": [] } }]
    })));
    assert!(has_snapshot_embeds(&json!({
        "message_snapshots": [
            { "message": { "embeds": [] } },
            { "message": { "embeds": [{ "title": "hi" }] } }
        ]
    })));
}

#[test]
fn menu_item_hidden_without_embeds_or_suppressed_flag() {
    assert!(menu_item(&json!({})).is_none());
    assert!(menu_item(&json!({ "flags": 0, "embeds": [] })).is_none());
    assert!(
        menu_item(&json!({
            "flags": 1 << 12,
            "embeds": [],
            "message_snapshots": [{ "message": { "embeds": [] } }]
        }))
        .is_none()
    );
}

#[test]
fn menu_item_shows_suppress_for_visible_embeds_and_snapshot_embeds() {
    let direct = menu_item(&json!({
        "flags": 0,
        "embeds": [{ "url": "https://example.com" }]
    }))
    .expect("direct embed item");
    assert_eq!(direct.id, "unsuppress-embeds");
    assert_eq!(direct.label, "Suppress Embeds");
    assert_eq!(direct.icon, Some(ICON_INVISIBLE));
    assert!(direct.danger);

    let snapshot = menu_item(&json!({
        "flags": 0,
        "embeds": [],
        "message_snapshots": [{ "message": { "embeds": [{ "title": "fwd" }] } }]
    }))
    .expect("snapshot embed item");
    assert_eq!(snapshot.id, "unsuppress-embeds");
    assert_eq!(snapshot.label, "Suppress Embeds");
    assert_eq!(snapshot.icon, Some(ICON_INVISIBLE));
    assert!(snapshot.danger);
}

#[test]
fn menu_item_shows_unsuppress_when_flag_is_set() {
    let item = menu_item(&json!({
        "flags": EMBED_SUPPRESSED,
        "embeds": []
    }))
    .expect("suppressed item");
    assert_eq!(item.id, "unsuppress-embeds");
    assert_eq!(item.label, "Unsuppress Embeds");
    assert_eq!(item.icon, Some(ICON_VISIBLE));
    assert!(!item.danger);
}
