use super::{
    names::{anonymous, rename},
    settings::{Method, Settings},
};
use serde_json::json;

fn named(method: Method) -> Settings {
    Settings {
        method,
        ..Settings::default()
    }
}

#[test]
fn names_go_and_kinds_stay() {
    let same = named(Method::Consistent);
    for (before, after) in [
        ("My Holiday.png", "image.png"),
        ("SPOILER_My Holiday.png", "SPOILER_image.png"),
        ("backup.of.me.tar.gz", "image.tar.gz"),
        ("secret", "image"),
    ] {
        assert_eq!(anonymous(before, &same), after);
    }
    let random = anonymous("me.png", &named(Method::Random));
    assert_eq!(random.len(), 7 + ".png".len());
    assert_ne!(random, anonymous("me.png", &named(Method::Random)));
}

#[test]
fn only_new_files_are_renamed() {
    let same = named(Method::Consistent);
    let mut body = json!({ "content": "me.png", "attachments": [
        { "id": "0", "filename": "me.png", "uploaded_filename": "a/me.png" },
        { "id": "1", "filename": "voice-message.ogg" },
        { "id": "5" },
    ]});
    assert!(rename(&mut body, "/attachments", &same));
    assert_eq!(
        body,
        json!({ "content": "me.png", "attachments": [
            { "id": "0", "filename": "image.png", "uploaded_filename": "a/me.png" },
            { "id": "1", "filename": "voice-message.ogg" },
            { "id": "5" },
        ]})
    );
    assert!(!rename(
        &mut json!({ "content": "Hi" }),
        "/attachments",
        &same
    ));
}
