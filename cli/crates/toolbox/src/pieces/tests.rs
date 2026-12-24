use super::{DOCUMENT, FILM, IMAGE, VIDEO, ending, fits, made};

const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">"#;

fn svg(inside: &str) -> String {
    format!("<?xml version=\"1.0\"?>\n<!-- a -->{SVG}{inside}</svg>\n")
}

fn drawn(kind: &str, inside: &str) -> Result<(), String> {
    fits(kind, "svg", svg(inside).as_bytes())
}

#[test]
fn a_drawing_that_carries_everything_it_needs_fits() {
    let inside = r##"<style><![CDATA[@font-face{src:url(data:font/woff2;base64,AA)} a>b{fill:url(#g)}]]></style>
        <defs><linearGradient id="g"/></defs><image href="data:image/png;base64,AA"/>
        <text x="1" y="2">Caf&#233; &amp; p&#xe3;o</text><path d="M0 0 L1 1" fill="url('#g')"/>"##;
    assert_eq!(drawn(IMAGE, inside), Ok(()));
    assert_eq!(drawn(VIDEO, inside), Ok(()));
}

#[test]
fn a_drawing_that_runs_or_reaches_outside_is_refused_with_what_to_do() {
    let refused = |inside: &str| drawn(IMAGE, inside).unwrap_err();
    assert!(refused("<script>1</script>").contains("<script"));
    assert!(refused("<foreignObject/>").contains("plain markup"));
    for outside in [
        r#"<image href="https://a.b/c.png"/>"#,
        r#"<image xlink:href = '//a.b/c.png'/>"#,
        "<style>@import 'x.css';</style>",
        "<style>a{background:url(\"https://a.b/c\")}</style>",
        "<style>a{background:url(../logo.png)}</style>",
    ] {
        assert!(refused(outside).contains("data: address"), "{outside}");
    }
}

#[test]
fn a_drawing_that_no_browser_would_turn_into_a_picture_is_refused() {
    let refused = |inside: &str| drawn(IMAGE, inside).unwrap_err();
    assert!(refused("<g><path></g>").contains("closes <path>"));
    assert!(refused("<g>").contains("</svg> closes <g>"));
    assert!(refused("<text>a &nbsp; b</text>").contains("&amp;"));
    assert!(refused("<text>this & that</text>").contains("&amp;"));
    let bare = |given: &str| fits(IMAGE, "svg", given.as_bytes()).unwrap_err();
    assert!(bare("<svg viewBox='0 0 1 1'/>").contains("xmlns"));
    assert!(bare("<svg xmlns=\"http://www.w3.org/2000/svg\"/>").contains("viewBox"));
    assert!(bare("hello").contains("no svg"));
    assert!(bare(&format!("{}{}", svg(""), svg(""))).contains("more than one root"));
    assert!(bare("<svg").contains("never closes"));
    assert!(bare(" ").contains("empty"));
}

#[test]
fn a_scene_moves_with_keyframes_alone() {
    let timed = r#"<circle r="1"><animate attributeName="r"/></circle>"#;
    assert_eq!(drawn(IMAGE, timed), Ok(()));
    assert!(drawn(VIDEO, timed).unwrap_err().contains("keyframes"));
}

#[test]
fn a_document_may_link_out_and_load_nothing() {
    let page = |given: &str| fits(DOCUMENT, "html", given.as_bytes());
    let linked = "<p><a class=\"x\" href=\"https://a.b\">site</a> &nbsp; <br></p>";
    assert_eq!(page(linked), Ok(()));
    assert!(page("<img src=\"https://a.b/c.png\">").is_err());
    assert!(page("<a href='x'>y</a><script src=x></script>").is_err());
    assert_eq!(fits(DOCUMENT, "md", b"# Plan\n![x](https://a.b)"), Ok(()));
}

#[test]
fn a_file_is_what_its_name_says_and_belongs_to_its_kind() {
    assert_eq!(ending("a/b.PNG"), Some("png"));
    assert_eq!((ending("a.exe"), ending("svg")), (None, None));
    assert_eq!((made("video"), made("code")), (Some(VIDEO), None));
    assert_eq!(fits(IMAGE, "png", b"\x89PNG\r\n\x1a\nrest"), Ok(()));
    assert!(
        fits(IMAGE, "png", b"<svg")
            .unwrap_err()
            .contains("real png")
    );
    assert!(
        fits(IMAGE, "mp4", b"")
            .unwrap_err()
            .contains("give svg, png")
    );
    assert_eq!(fits(VIDEO, "mp4", b"\0\0\0\x18ftypisom"), Ok(()));
    let mut long = b"\0\0\0\x18ftypisom".to_vec();
    long.resize(FILM + 1, 0);
    assert!(
        fits(VIDEO, "mp4", &long)
            .unwrap_err()
            .contains("over 25 MB")
    );
    assert!(
        fits(DOCUMENT, "md", &[0xff, 0xfe])
            .unwrap_err()
            .contains("UTF-8")
    );
}
