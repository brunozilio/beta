use super::register;
use harness::workflow::Definitions;
use json::parse;

#[test]
fn registering_the_same_definition_twice_keeps_one() {
    let mut definitions = Definitions::new();
    let params = parse(
        r#"{"definitions":[{"name":"a","version":1,"start":"s","nodes":[{"id":"s","kind":"step"}]}]}"#,
    )
    .unwrap();
    register(&mut definitions, &params).unwrap();
    let again = register(&mut definitions, &params).unwrap();
    let kept = again.get("registered").and_then(|kept| kept.as_array());
    assert_eq!(kept.map(<[json::Value]>::len), Some(1));
}
