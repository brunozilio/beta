use super::arguments;

#[test]
fn arguments_are_a_json_object_and_empty_means_none() {
    assert_eq!(arguments("").unwrap(), "{}");
    assert_eq!(
        arguments(r#" {"severity":"P1"} "#).unwrap(),
        r#"{"severity":"P1"}"#
    );
    assert!(arguments("[1]").is_err() && arguments("severity").is_err());
}
