use super::parse;
use crate::Value;

#[test]
fn parses_nested_values_in_order() {
    let value = parse(r#"{"b": [1, 2.5, true, null], "a": "x"}"#).unwrap();
    assert_eq!(value.to_json(), r#"{"b":[1,2.5,true,null],"a":"x"}"#);
    assert_eq!(value.get("a").and_then(Value::as_str), Some("x"));
}

#[test]
fn decodes_escapes_and_surrogate_pairs() {
    let value = parse(r#""line\né 😀""#).unwrap();
    assert_eq!(value, Value::String("line\né 😀".to_string()));
}

#[test]
fn rejects_trailing_text_and_deep_nesting() {
    assert!(parse("1 2").is_err());
    assert!(parse(&"[".repeat(200)).is_err());
}
