use super::{Element, read};

fn parsed(text: &str) -> Result<Element, String> {
    read(text, 1_000_000)
}

#[test]
fn text_is_whole_whatever_comments_and_sections_cut_it() {
    let root = parsed("<a>admin<!-- x -->.evil<![CDATA[&<]]>&amp;</a>").unwrap();
    assert_eq!(root.value(), Ok("admin.evil&<&"));
    assert!(parsed("<a>x<b/>y</a>").unwrap().value().is_err());
}

#[test]
fn a_prefix_means_what_the_nearest_declaration_says() {
    let root = parsed(r#"<a xmlns="urn:1" xmlns:p="urn:2"><p:b x="1" p:x="2"/><c xmlns=""/></a>"#);
    let root = root.unwrap();
    assert!(root.is("urn:1", "a"));
    let inner = root.only("urn:2", "b").unwrap();
    assert_eq!(inner.attribute("x"), Some("1"));
    assert!(root.only("", "c").is_ok());
}

#[test]
fn what_a_sign_in_never_needs_is_refused() {
    let deep = format!("{}{}", "<a>".repeat(60), "</a>".repeat(60));
    let wide = format!("<a>{}</a>", "<b/>".repeat(30_000));
    for wrong in [
        "<!DOCTYPE a [<!ENTITY x \"y\">]><a>&x;</a>",
        "<!DOCTYPE a SYSTEM \"file:///etc/passwd\"><a/>",
        "<a>&x;</a>",
        "<a>&#0;</a>",
        "<a>&#xD800;</a>",
        "<a>&#+65;</a>",
        "<a>\u{0}</a>",
        "<a><?php x?></a>",
        "<?xml version=\"1.0\" encoding=\"utf-16\"?><a/>",
        "<a b=\"1\" b=\"2\"/>",
        "<a xmlns:p=\"urn:1\" xmlns:q=\"urn:1\" p:b=\"1\" q:b=\"2\"/>",
        "<a xmlns:p=\"urn:1\" xmlns:p=\"urn:2\"/>",
        "<p:a/>",
        "<a xmlns:p=\"\"/>",
        "<a xmlns:xml=\"urn:x\"/>",
        "<a xmlns=\"http://www.w3.org/2000/xmlns/\"/>",
        "<a b=1/>",
        "<a b=\"<\"/>",
        "<a b=\"1\"c=\"2\"/>",
        "<a:b:c/>",
        "<1a/>",
        "<a></b>",
        "<a>",
        "<a/><b/>",
        "<a/>x",
        "x<a/>",
        "<a>]]></a>",
        "<a><!-- x -- y --></a>",
        "",
        deep.as_str(),
        wide.as_str(),
    ] {
        assert!(parsed(wrong).is_err(), "{}", &wrong[..wrong.len().min(60)]);
    }
    assert!(read("<a>long</a>", 5).is_err());
}

#[test]
fn a_mark_at_the_start_and_comments_around_are_fine() {
    let text = "\u{feff}<?xml version='1.0' encoding='UTF-8'?>\r\n<!-- a --><a b='1&#10;2\n3'/>\n";
    let root = parsed(text).unwrap();
    assert_eq!(root.attribute("b"), Some("1\n2 3"));
}

#[test]
fn namespaces_declared_again_and_again_cannot_grow_the_tree_past_its_text() {
    let long = "u".repeat(100);
    let declared: String = (0..63)
        .map(|n| format!(r#" xmlns:p{n}="urn:{n}{long}""#))
        .collect();
    let again = r#"<b xmlns:p0="urn:x"/>"#.repeat(1_000);
    let text = format!("<a{declared}>{again}</a>");
    assert!(text.len() < 40_000);
    let refused = parsed(&text).unwrap_err();
    assert!(refused.contains("namespaces"), "{refused}");
    let fair = format!("<a{declared}>{}</a>", r#"<b xmlns:p0="urn:x"/>"#.repeat(10));
    assert!(parsed(&fair).is_ok());
}
