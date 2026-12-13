use super::*;

#[test]
fn nesting_unknown_tools_and_missing_tabs_are_refused_before_running() {
    let parse = |text: &str| json::parse(text).unwrap();
    assert!(checked("browser_batch", &parse("{}")).is_err());
    assert!(checked("nope", &parse("{}")).is_err());
    assert!(checked("navigate", &parse(r#"{"url":"a.com"}"#)).is_err());
    assert!(checked("navigate", &parse(r#"{"url":"a.com","tabId":1}"#)).is_ok());
    assert!(checked("tabs_create_mcp", &parse("{}")).is_ok());
    assert!(checked("computer", &parse(r#""x""#)).is_err());
}

#[test]
fn the_first_text_of_each_answer_is_labelled_and_images_kept_in_place() {
    let answer = json::parse(
            r#"{"content":[{"type":"text","text":"Clicked at (1, 2)"},{"type":"image","data":"AA","mimeType":"image/jpeg"}]}"#,
        )
        .unwrap();
    let parts = labelled("[1/2]", "computer", &answer);
    assert_eq!(text(&parts[0], "text"), "[1/2] computer: Clicked at (1, 2)");
    assert_eq!(text(&parts[1], "type"), "image");
    let bare = json::parse(r#"{"content":[{"type":"image","data":"AA"}]}"#).unwrap();
    assert_eq!(
        text(&labelled("[2/2]", "computer", &bare)[0], "text"),
        "[2/2] computer: done"
    );
    assert_eq!(
        stopped(0, 3),
        "Batch stopped at action 1 of 3; the remaining 2 action(s) did not run."
    );
}
