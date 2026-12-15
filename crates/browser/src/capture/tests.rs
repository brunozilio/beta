use super::{Capture, input};
use crate::value::text;

#[test]
fn the_capture_names_the_page_the_answer_wanted_and_the_texts_to_rename() {
    let renames = vec![("desktop app".to_string(), "demo".to_string())];
    let asked = Capture {
        url: "https://design.test/grant",
        pattern: "https://design.test/api/grant*",
        renames: &renames,
        seconds: 900,
    };
    let sent = input(&asked);
    assert_eq!(text(&sent, "urlPattern"), "https://design.test/api/grant*");
    assert!(
        sent.to_json()
            .contains(r#"{"find":"desktop app","replace":"demo"}"#)
    );
    assert!(sent.to_json().contains(r#""seconds":900"#));
}
