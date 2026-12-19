use super::*;

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn names_the_paths_added_removed_and_changed() {
    let before = parsed(r#"{"input":{"a":1,"b":2},"steps":{"x":{"s":"ok"}},"signals":{}}"#);
    let after = parsed(r#"{"input":{"a":1,"b":3},"steps":{"y":1},"signals":{"go":true}}"#);
    let diff = Diff::between(&before, &after);
    assert_eq!(diff.added, ["steps.y", "signals.go"]);
    assert_eq!(diff.removed, ["steps.x"]);
    assert_eq!(diff.changed, ["input.b"]);
    assert!(!diff.is_empty());
}

#[test]
fn compares_lists_item_by_item() {
    let diff = Diff::between(&parsed(r#"{"l":[1,2,3]}"#), &parsed(r#"{"l":[1,5]}"#));
    assert_eq!(diff.changed, ["l.1"]);
    assert_eq!(diff.removed, ["l.2"]);
    let grown = Diff::between(&parsed(r#"{"l":[]}"#), &parsed(r#"{"l":[1]}"#));
    assert_eq!(grown.added, ["l.0"]);
}

#[test]
fn a_value_that_changes_type_is_changed_whole() {
    let diff = Diff::between(&parsed(r#"{"a":{"b":1}}"#), &parsed(r#"{"a":[1]}"#));
    assert_eq!(diff.changed, ["a"]);
    assert!(diff.added.is_empty() && diff.removed.is_empty());
}

#[test]
fn equal_states_have_an_empty_diff() {
    let state = parsed(r#"{"a":{"b":[1,{"c":null}]}}"#);
    assert!(Diff::between(&state, &state).is_empty());
}

#[test]
fn reads_back_what_it_writes_and_refuses_the_wrong_shape() {
    let diff = Diff {
        added: vec!["a".to_string()],
        removed: Vec::new(),
        changed: vec!["b.c".to_string()],
    };
    assert_eq!(Diff::from_json(&diff.to_json()).unwrap(), diff);
    assert_eq!(Diff::from_json(&parsed("{}")).unwrap(), Diff::default());
    assert!(Diff::from_json(&parsed(r#"{"added":"a"}"#)).is_err());
    assert!(Diff::from_json(&parsed(r#"{"moved":[]}"#)).is_err());
}
