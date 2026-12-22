use super::{place, public};

#[test]
fn only_a_public_address_is_asked_for_a_client_s_document() {
    for near in [
        "127.0.0.1",
        "10.0.0.8",
        "169.254.169.254",
        "100.64.0.1",
        "::1",
        "fd00::1",
        "::ffff:10.0.0.1",
        "0.0.0.0",
    ] {
        assert!(!public(near.parse().unwrap()), "{near}");
    }
    assert!(public("93.184.216.34".parse().unwrap()));
    assert!(public("2606:2800:220:1::1".parse().unwrap()));
    assert_eq!(
        place("https://a.test/c.json"),
        Some(("a.test".to_string(), 443))
    );
    assert_eq!(place("https://a@b.test/c"), None);
    assert_eq!(place("http://a.test/c"), None);
}
