use super::{
    emojis::without_emojis,
    keywords::{matches, parse},
    media::Media,
    state::State,
};
use std::collections::BTreeMap;
fn read(json: &str) -> Option<Media> {
    Media::read(&serde_json::from_str(json).unwrap())
}

#[test]
fn keywords_match_whole_words_unless_starred() {
    assert!(matches("my cat.png", "cat"));
    assert!(matches("my_cat_2", "cat"));
    assert!(!matches("category", "cat"));
    assert!(matches("category", "cat*"));
    assert!(!matches("bobcat", "cat*"));
    assert!(matches("bobcat", "*cat"));
    assert!(matches("والقطة", "قط"));
    assert_eq!(
        parse(" Cat, dog\nCAT, *, ,big spider"),
        ["cat", "dog", "big spider"]
    );
}

#[test]
fn messages_hide_by_keyword_until_chosen_by_hand() {
    let json = r#"{"id":"7","content":"Look","attachments":[{"filename":"Spider.PNG"}],
        "embeds":[{"author":{"name":"Bob"},"fields":[{"name":"a","value":"Snake"}]}]}"#;
    let mut found = read(json).unwrap();
    assert!(found.has_text && found.attachments && found.embeds);
    for word in ["look", "spider", "bob", "snake"] {
        assert!(matches(&found.text, word), "{word}");
    }
    let mut state = State {
        enabled: true,
        keywords: vec!["snake".into()],
        revision: 0,
        choices: BTreeMap::new(),
    };
    assert!(state.hidden(7, &mut found));
    state.keywords.clear();
    state.revision += 1;
    assert!(!state.hidden(7, &mut found));
    state.choices.insert(7, true);
    assert!(state.hidden(7, &mut found));
    state.enabled = false;
    assert!(!state.hidden(7, &mut found));
}

#[test]
fn only_messages_with_media_are_read() {
    let forwarded = r#"{"id":"7","content":"","message_snapshots":[{"message":
        {"content":"Hi","attachments":[{"filename":"spider.png"}]}}]}"#;
    let found = read(forwarded).unwrap();
    assert!(matches(&found.text, "spider") && !found.has_text);
    assert!(read(r#"{"id":"7","content":"Hi","embeds":[]}"#).is_none());
}

#[test]
fn emojis_are_media_apart_from_the_words_around_them() {
    for (text, words) in [
        ("hi <:cat_1:123> there", "hi  there"),
        ("<a:cat:123><:b:1>", ""),
        ("👩🏽‍🚀 ok 1️⃣", " ok "),
        ("❤️", ""),
        ("⭐", ""),
    ] {
        assert_eq!(without_emojis(text).as_deref(), Some(words), "{text}");
    }
    for text in [
        "",
        "1 < 2 > 0",
        "<@123> :cat:",
        "<:cat:>",
        "<:a b:1>",
        "الف™",
    ] {
        assert_eq!(without_emojis(text), None, "{text}");
    }
    let emoji = read(r#"{"id":"7","content":"<:Spider:1>"}"#).unwrap();
    assert!(!emoji.has_text && !emoji.attachments && matches(&emoji.text, "spider"));
    assert!(read(r#"{"id":"7","content":"Hi 😀"}"#).unwrap().has_text);
}
