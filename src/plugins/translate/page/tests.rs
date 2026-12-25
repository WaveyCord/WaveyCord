use super::providers::server;
#[test]
fn a_key_stays_with_its_server() {
    assert_eq!(server("https://a.com/v1"), server("https://a.com/v2"));
    assert_ne!(server("https://a.com/v1"), server("https://b.com/v1"));
    assert_ne!(server("https://a.com"), server("https://a.co"));
}
