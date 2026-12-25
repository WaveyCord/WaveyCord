use super::{
    links::clean,
    rules::{Provider, RULES, providers},
};
use crate::web;
use serde_json::json;

fn rules() -> Vec<Provider> {
    providers(&json!({ "providers": {
        "all": {
            "urlPattern": ".*", "completeProvider": false,
            "rules": ["(?:%3F)?utm(?:_[a-z_]*)?", "fbclid"], "rawRules": [],
            "exceptions": ["^https?://keep\\.example/"],
        },
        "shop": {
            "urlPattern": "^https?://shop\\.example", "completeProvider": false,
            "rules": [], "rawRules": ["/ref=[^/?]*"], "referralMarketing": ["tag"],
        },
        "ads": { "urlPattern": "ads", "completeProvider": true },
        "odd": { "urlPattern": ".*", "rules": ["id"], "exceptions": ["(?!x)"] },
    }}))
}

#[test]
fn links_lose_what_tracks_them_and_nothing_else() {
    for (before, after) in [
        ("https://a.b/?utm_source=x", "https://a.b/"),
        (
            "https://a.b/?id=1&utm_source=x&q=2#top",
            "https://a.b/?id=1&q=2#top",
        ),
        ("see https://a.b/?FBCLID=1, ok", "see https://a.b/, ok"),
        ("<https://a.b/?fbclid=1>", "<https://a.b/>"),
        (
            "https://shop.example/x/ref=abc?tag=me&n=1",
            "https://shop.example/x?n=1",
        ),
        (
            "https://keep.example/?utm_source=x",
            "https://keep.example/?utm_source=x",
        ),
        (
            "https://ads.b/?id=1&fbclidx=2",
            "https://ads.b/?id=1&fbclidx=2",
        ),
        ("no links, utm_source=x", "no links, utm_source=x"),
    ] {
        assert_eq!(clean(&rules(), before), after);
    }
}

#[test]
#[ignore = "needs the network"]
fn published_rules_work() {
    let answer = web::get(RULES, &[]).unwrap();
    let rules = answer.json().unwrap();
    let listed = rules["providers"].as_object().unwrap().len();
    let providers = providers(&rules);
    println!("{} of {listed} providers", providers.len());
    assert!(providers.len() * 10 > listed * 8);
    assert_eq!(
        clean(&providers, "https://example.com/a?utm_source=x&id=1"),
        "https://example.com/a?id=1"
    );
}
