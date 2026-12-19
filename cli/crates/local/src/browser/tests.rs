use super::*;

#[test]
fn web_addresses_are_accepted() {
    assert!(checked("https://example.com/a?b=c&d=e").is_ok());
    assert!(checked("http://127.0.0.1:8080/x").is_ok());
}

#[test]
fn anything_else_is_refused() {
    for url in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "ftp://example.com",
        "-a /Applications/Calculator.app",
        "https://a.com/x y",
        "https://a.com/\nx",
        "",
    ] {
        assert!(checked(url).is_err(), "{url}");
    }
}
