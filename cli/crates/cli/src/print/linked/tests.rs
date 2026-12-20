use super::Linked;
use crate::print::testing::talking;
use sdk::ports::Browser;

#[test]
fn a_page_to_open_is_told_to_whoever_is_on_the_other_side_and_opened_nowhere_here() {
    let (printer, sink, _) = talking(&[]);
    let browser = Linked(&printer);
    browser.open("https://a.test/x", Some("AB-12")).unwrap();
    browser.open("https://a.test/y", None).unwrap();
    let told: Vec<String> = sink.events().iter().map(|each| each.to_json()).collect();
    assert_eq!(
        told,
        [
            r#"{"type":"link","url":"https://a.test/x","code":"AB-12"}"#,
            r#"{"type":"link","url":"https://a.test/y","code":""}"#
        ]
    );
}
