use super::{Drawing, read};
use crate::preview::LARGEST;

fn drawn(screen: &str, decisions: &str) -> Result<Drawing, String> {
    let screen = json::Value::String(screen.to_string()).to_json();
    let text =
        format!(r#"{{"screen":{screen},"width":1280,"height":800,"decisions":{decisions}}}"#);
    read(&json::parse(&text).unwrap())
}

const LIST: &str = r#"{"name":"List","options":[{"name":"Table","html":"<table></table>"},{"name":"By day","html":"<ol></ol>"}]}"#;

#[test]
fn the_picked_options_take_their_places_and_the_first_one_stands_until_then() {
    let filter = r#"{"name":"Filter","options":[{"name":"Tabs","html":"<nav></nav>"}]}"#;
    let page = "<style>p{}</style>{{Filter}}<main>{{List}}</main>";
    let drawing = drawn(page, &format!("[{LIST},{filter}]")).unwrap();
    assert!(drawing.decisions[0].open() && !drawing.decisions[1].open());
    let by_day = "<style>p{}</style><nav></nav><main><ol></ol></main>";
    assert_eq!(drawing.composed(&[1, 0]), by_day);
    assert!(drawing.composed(&[]).contains("<table>"));
    assert_eq!(read(&drawing.value()), Ok(drawing));
}

#[test]
fn a_decision_drawn_again_as_picked_keeps_the_options_it_had() {
    let before = drawn("{{List}}", &format!("[{LIST}]")).unwrap();
    let again = r#"[{"name":"List","options":[{"name":"By day","html":"<ul></ul>"}]}]"#;
    let now = drawn("<p>{{List}}", again).unwrap().carrying(&before);
    let names: Vec<&str> = now.decisions[0]
        .options
        .iter()
        .map(|idea| &*idea.name)
        .collect();
    assert_eq!(names, ["By day", "Table"]);
    assert_eq!(now.composed(&[0]), "<p><ul></ul>");
}

#[test]
fn a_whole_document_is_drawn_and_kept_without_its_meta_tags() {
    let page = "<!doctype html><html><head><meta charset=\"utf-8\"><META name=viewport content='width=1280'/><style>p{}</style></head><body>Ação {{List}}</body></html>";
    let list = LIST.replace("<ol></ol>", "<meta name=a><ol></ol>");
    let drawing = drawn(page, &format!("[{list}]")).unwrap();
    let kept =
        "<!doctype html><html><head><style>p{}</style></head><body>Ação {{List}}</body></html>";
    assert_eq!(drawing.screen, kept);
    assert_eq!(drawing.decisions[0].options[1].html, "<ol></ol>");
    assert_eq!(read(&drawing.value()), Ok(drawing));
}

#[test]
fn what_is_left_without_the_meta_tags_is_still_checked() {
    let why = |screen: &str| drawn(screen, &format!("[{LIST}]")).unwrap_err();
    assert!(why("{{List}}<<meta>script>").contains("<script>"));
    assert!(why("{{List}}<scr<meta>ipt>").contains("<meta>"));
    assert!(why("{{List}}<me<meta>ta http-equiv=refresh>").contains("<meta>"));
    assert!(why("{{List}}<meta charset=utf-8").contains("<meta>"));
    assert!(why("<meta charset=utf-8>").contains("screen: a preview is empty"));
}

#[test]
fn a_meta_tag_an_option_shows_as_text_is_refused_and_never_cut() {
    let list = LIST.replace("<ol></ol>", "Use <meta> here");
    for screen in [
        "<textarea>{{List}}</textarea>",
        "<head><meta charset=utf-8></head><p title=\"{{List}}\">a</p>",
    ] {
        let why = drawn(screen, &format!("[{list}]")).unwrap_err();
        assert!(why.contains("<meta>"), "{screen}: {why}");
    }
    let drawing = drawn("<p>{{List}}</p>", &format!("[{list}]")).unwrap();
    assert_eq!(drawing.composed(&[1]), "<p>Use  here</p>");
}

#[test]
fn an_option_is_cleaned_as_the_svg_or_the_page_around_it_reads_it() {
    let icon = |html: &str| LIST.replace("<ol></ol>", html);
    let list = icon("<title/><meta charset=utf-8><circle/>");
    let drawing = drawn("<svg>{{List}}</svg>", &format!("[{list}]")).unwrap();
    assert_eq!(drawing.composed(&[1]), "<svg><title/><circle/></svg>");
    let why = drawn("<p>{{List}}</title>", &format!("[{list}]")).unwrap_err();
    assert!(why.contains("<meta>"), "{why}");
    let list = icon("<![CDATA[Use <meta> here]]>");
    let why = drawn("<svg><text>{{List}}</text></svg>", &format!("[{list}]")).unwrap_err();
    assert!(why.contains("<meta>"), "{why}");
}

#[test]
fn a_meta_tag_that_only_some_picks_together_show_as_text_is_refused() {
    let box_ = r#"{"name":"Box","options":[{"name":"Open","html":"<textarea>"},{"name":"Shut","html":"<textarea></textarea>"}]}"#;
    let list = LIST.replace("<ol></ol>", "Use <meta>");
    let page = "{{Box}}{{List}}</textarea>";
    let why = drawn(page, &format!("[{box_},{list}]")).unwrap_err();
    assert!(why.contains("<meta>"), "{why}");
    assert!(drawn(page, &format!("[{box_},{LIST}]")).is_ok());
}

#[test]
fn no_mix_of_picks_puts_a_refused_tag_together() {
    let two = |name: &str, (one, other): (&str, &str)| {
        format!(
            r#"{{"name":"{name}","options":[{{"name":"A","html":"{one}"}},{{"name":"B","html":"{other}"}}]}}"#
        )
    };
    for (screen, first, second, tag) in [
        ("<meta>{{One}}{{Two}}", ("<me", "x"), ("y", "ta>"), "<meta>"),
        ("{{One}}{{Two}}", ("<me", "x"), ("y", "ta>"), "<meta>"),
        ("{{One}}{{Two}}", ("x", "<scr"), ("ipt>", "y"), "<script>"),
    ] {
        let decisions = format!("[{},{}]", two("One", first), two("Two", second));
        let why = drawn(screen, &decisions).unwrap_err();
        assert!(why.contains(tag), "{screen}: {why}");
    }
}

#[test]
fn a_page_that_grows_past_the_limit_is_refused_before_it_is_put_together() {
    let html = "a".repeat(LARGEST / 2);
    let list = LIST.replace("<ol></ol>", &html);
    let many = "{{List}}".repeat(10_000);
    for screen in [format!("<meta content='{many}'>{{{{List}}}}"), many] {
        let why = drawn(&screen, &format!("[{list}]")).unwrap_err();
        assert!(why.contains("the drawing is over"), "{why}");
    }
}

#[test]
fn a_page_that_only_passes_the_limit_until_its_short_options_go_in_is_drawn() {
    let one = |name: &str, html: &str| {
        format!(r#"{{"name":"{name}","options":[{{"name":"A","html":"{html}"}}]}}"#)
    };
    let decisions = format!("[{},{}]", one("A", &"a".repeat(80_000)), one("B", "b"));
    let page = |times: usize| format!("{}{}", "{{A}}".repeat(times), "{{B}}".repeat(10_000));
    for meta in ["", "<meta>"] {
        let drawing = drawn(&format!("{meta}{}", page(2)), &decisions).unwrap();
        assert_eq!(drawing.composed(&[0, 0]).len(), 170_000);
        assert!(drawn(&format!("{meta}{}", page(3)), &decisions).is_err());
    }
}

#[test]
fn a_drawing_that_is_wrong_says_what_to_change() {
    let why = |screen: &str, decisions: &str| drawn(screen, decisions).unwrap_err();
    assert!(why("<p>", &format!("[{LIST}]")).contains("screen has no {{List}}"));
    assert!(why("{{List}}", "[]").contains("one to 6 decisions"));
    assert!(why("{{List}}", &format!("[{LIST},{LIST}]")).contains("named List"));
    let one = |name: &str, html: &str| {
        format!(r#"[{{"name":"{name}","options":[{{"name":"A","html":"{html}"}}]}}]"#)
    };
    assert!(why("{{List}}", &one("List", "<script>")).contains("A: a preview holds <script>"));
    assert!(why("<scr{{List}}", &one("List", "ipt>")).contains("<script>"));
    assert!(why("{{List}}", &one("a: b", "x")).contains("without a colon"));
    assert!(why("{{List}}", r#"[{"name":"List","options":[]}]"#).contains("one to 3 options"));
    let long = "a".repeat(LARGEST - 4);
    assert!(why("{{List}}<p>", &one("List", &long)).contains("the drawing is over"));
    let small = r#"{"screen":"{{List}}","width":20,"height":800,"decisions":[]}"#;
    let small = small.replace("[]", &format!("[{LIST}]"));
    let why = read(&json::parse(&small).unwrap()).unwrap_err();
    assert_eq!(why, "width is the size of the screen, 320 to 1600 pixels");
}
