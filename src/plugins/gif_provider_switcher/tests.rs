use super::requests::with_provider;
#[test]
fn searches_ask_the_chosen_provider() {
    for (before, after) in [
        ("/gifs/trending", "/gifs/trending?provider=tenor"),
        ("/gifs/search?q=a", "/gifs/search?q=a&provider=tenor"),
        (
            "/gifs/search?provider=klipy&q=a",
            "/gifs/search?q=a&provider=tenor",
        ),
    ] {
        assert_eq!(with_provider(before, "tenor"), after);
    }
}
