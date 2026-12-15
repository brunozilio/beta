use super::{Fields, TEXT_LIMIT, id, name, time, whole};
use json::Value;

fn data(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn a_reader_refuses_an_unknown_field_naming_the_ones_it_knows() {
    let value = data(r#"{"run":"a","surprise":1}"#);
    let error = Fields::of(&value, "hello", &["run", "events"])
        .err()
        .unwrap();
    assert_eq!(
        error,
        "hello has an unknown field \"surprise\"; remove it or use one of: run, events"
    );
}

#[test]
fn an_unknown_field_name_is_shown_short_and_without_control_characters() {
    let key = format!("x\n{}", "y".repeat(500));
    let value = Value::Object(vec![(key, Value::Null)]);
    let error = Fields::of(&value, "hello", &["run"]).err().unwrap();
    assert!(!error.contains('\n') && error.len() < 200, "{error}");
}

#[test]
fn a_missing_optional_field_and_a_null_one_read_the_same() {
    let value = data(r#"{"node":null}"#);
    let fields = Fields::of(&value, "ctx", &["node", "notes", "span"]).unwrap();
    assert_eq!(fields.name_or("node"), Ok(None));
    assert_eq!(fields.names("notes"), Ok(Vec::new()));
    assert_eq!(fields.id("span"), Ok(String::new()));
    assert!(fields.value("node").is_ok());
    assert!(
        fields
            .value("notes")
            .unwrap_err()
            .contains("null if it is empty")
    );
}

#[test]
fn numbers_are_whole_in_range_and_times_may_be_before_1970() {
    assert_eq!(whole(&data("7"), "n"), Ok(7));
    assert!(whole(&data("9007199254740992"), "n").is_err());
    assert!(whole(&data("1e300"), "n").is_err());
    assert_eq!(time(&data("-5"), "t"), Ok(-5));
    assert!(
        time(&data("0.5"), "t")
            .unwrap_err()
            .contains("whole milliseconds")
    );
}

#[test]
fn an_id_may_be_empty_but_a_name_may_not_and_neither_may_be_too_long() {
    assert_eq!(id(&data(r#""""#), "trace"), Ok(String::new()));
    assert!(name(&data(r#""  ""#), "node").is_err());
    let long = Value::String("n".repeat(super::NAME_LIMIT + 1));
    assert!(name(&long, "node").unwrap_err().contains("shorten it"));
}

#[test]
fn a_text_longer_than_the_limit_is_refused() {
    let value = Value::Object(vec![(
        "block".into(),
        Value::String("b".repeat(TEXT_LIMIT + 1)),
    )]);
    let fields = Fields::of(&value, "hook result", &["block"]).unwrap();
    assert!(fields.text_or("block").unwrap_err().contains("shorten it"));
}
