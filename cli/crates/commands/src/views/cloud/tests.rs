use super::address;

#[test]
fn an_address_is_https_unless_it_is_this_computer() {
    for (given, wanted) in [
        ("beta.acme.com", "https://beta.acme.com"),
        (" https://Beta.acme.com/ ", "https://beta.acme.com"),
        ("https://acme.com:8443", "https://acme.com:8443"),
        ("http://localhost:4749", "http://localhost:4749"),
        ("http://[::1]:4749", "http://[::1]:4749"),
    ] {
        assert_eq!(address(given), Ok(wanted.to_string()), "{given}");
    }
    assert!(address("http://acme.com").unwrap_err().contains("https"));
    assert!(address("http://localhost.acme.com").is_err());
    for given in [
        "",
        "https://",
        "ftp://a.b",
        "a b.com",
        "https://a@b.com",
        "https://a.com/x",
    ] {
        assert!(address(given).is_err(), "{given}");
    }
}
