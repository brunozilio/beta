use super::{asked, encoded, host, origin};

#[test]
fn queries_are_written_and_read_as_a_browser_does() {
    assert_eq!(encoded("a = é"), "a%20%3D%20%C3%A9");
    assert_eq!(asked("q=a%20b+c&fresh", "q").as_deref(), Some("a b c"));
    assert_eq!(asked("q=a&fresh", "fresh").as_deref(), Some(""));
    assert_eq!(asked("q=%zz%é", "q").as_deref(), Some("%zz%é"));
    assert_eq!(asked("", "q"), None);
}

#[test]
fn an_address_gives_its_origin_and_host() {
    assert_eq!(origin("https://a.b:8/c?d"), "https://a.b:8");
    assert_eq!(host("https://a.b:8/c?d"), "a.b:8");
    assert_eq!(origin("nothing"), "");
}
