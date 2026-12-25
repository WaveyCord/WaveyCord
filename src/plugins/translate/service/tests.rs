use super::{
    deepl::deepl,
    google::google,
    kagi::kagi,
    models::{by_model, mixed},
};
use crate::plugins::translate::settings::Settings;
/// Asks the real one: `cargo test -- --ignored google_translates`.
#[test]
#[ignore = "needs the network"]
fn google_translates() {
    let found = google("Good morning", "auto", "fr").unwrap();
    assert_eq!(found.from, "English");
    assert!(
        found.text.to_lowercase().contains("bonjour"),
        "{}",
        found.text
    );
}

#[test]
fn mixed_mode_needs_two_sources() {
    let settings = Settings {
        sources: vec!["google".into(), "google".into()],
        ..Settings::default()
    };
    let error = mixed(&settings, "Hi", "auto", "fr", &|_| {}).unwrap_err();
    assert!(error.contains("two"));
}

#[test]
fn keys_are_asked_for_before_anything_is_sent() {
    let settings = Settings::default();
    assert!(deepl(&settings, false, "Hi", "", "fr").is_err());
    assert!(kagi(&settings, "Hi", "auto", "fr").is_err());
    let (provider, model) = settings.model("").unwrap();
    assert!(by_model(provider, model, "Hi", "auto", "fr").is_err());
}
