use super::patch;
use crate::testing::parsed;

#[test]
fn a_patch_holds_only_the_fields_and_items_that_changed() {
    let before = parsed(
        r#"{"id":"c","state":"running","due":1,"items":[{"id":"1"},{"id":"2","text":"a"}]}"#,
    );
    let now = parsed(
        r#"{"id":"c","state":"idle","items":[{"id":"1"},{"id":"2","text":"ab"},{"id":"3"}]}"#,
    );
    let wanted = r#"{"set":{"state":"idle"},"drop":["due"],"items":[[1,{"id":"2","text":"ab"}],[2,{"id":"3"}]],"count":3}"#;
    assert_eq!(patch(&before, &now), parsed(wanted));
}

#[test]
fn a_patch_of_a_shorter_conversation_says_how_many_items_stay() {
    let before = parsed(r#"{"items":[{"id":"1"},{"id":"2"}]}"#);
    let now = parsed(r#"{"items":[{"id":"1"}]}"#);
    let wanted = r#"{"set":{},"drop":[],"items":[],"count":1}"#;
    assert_eq!(patch(&before, &now), parsed(wanted));
}
