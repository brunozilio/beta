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

#[test]
fn a_number_follows_the_json_grammar_and_stays_finite() {
    for good in ["0", "-0", "10", "-1.5", "0.25", "1e3", "1E-2", "2.5e+3"] {
        assert!(parse(good).is_ok(), "{good}");
    }
    for bad in [
        "01", "-01", "1.", "-.5", ".5", "-", "1e", "1e+", "+1", "1.e3",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    let huge = parse("1e999").unwrap_err();
    assert!(huge.contains("too large"), "{huge}");
    assert!(parse(r#"{"input":-1e999}"#).is_err());
    assert_eq!(parse("1e-999"), Ok(Value::Number(0.0)));
}

#[test]
fn a_surrogate_escape_is_taken_only_as_a_whole_pair() {
    assert_eq!(parse(r#""😀""#), Ok(Value::String("😀".to_string())));
    for bad in [
        r#""\uD800A""#,
        r#""\uD800A""#,
        r#""\uD800""#,
        r#""\uD800\n""#,
        r#""\uDC00""#,
        r#""\uD83D\uD83D""#,
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn a_unicode_escape_takes_exactly_four_hex_digits() {
    assert_eq!(parse(r#""é""#), Ok(Value::String("é".to_string())));
    for bad in [r#""\u+041""#, r#""\u-041""#, r#""\u41""#, r#""\u00g1""#] {
        assert!(parse(bad).is_err(), "{bad}");
    }
}

#[test]
fn an_object_that_names_a_key_twice_is_refused_at_any_depth() {
    for repeated in [
        r#"{"action":"screenshot","action":"left_click"}"#,
        r#"{"a":{"b":1,"b":2}}"#,
        r#"[{"x":1},{"y":2,"y":3}]"#,
    ] {
        let error = parse(repeated).unwrap_err();
        assert!(error.contains("twice"), "{repeated}: {error}");
    }
    assert!(parse(r#"{"a":{"a":1},"b":[{"a":2}]}"#).is_ok());
}
