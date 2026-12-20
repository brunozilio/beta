use super::*;

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

#[test]
fn refuses_a_value_that_is_not_an_object() {
    let error = Fields::of(&parsed("[1]"), "node", &["id"]).err().unwrap();
    assert!(error.contains("node must be a JSON object"), "{error}");
}

#[test]
fn refuses_an_unknown_field_and_names_the_known_ones() {
    let error = Fields::of(&parsed(r#"{"id":"a","colour":1}"#), "node", &["id"])
        .err()
        .unwrap();
    assert!(error.contains("unknown field \"colour\""), "{error}");
    assert!(error.contains("id"), "{error}");
}

#[test]
fn refuses_a_field_given_twice() {
    let value = Value::Object(vec![
        ("id".into(), Value::String("a".into())),
        ("id".into(), Value::String("b".into())),
    ]);
    let error = Fields::of(&value, "node", &["id"]).err().unwrap();
    assert!(error.contains("twice"), "{error}");
}

#[test]
fn treats_null_as_absent_for_optional_fields_but_keeps_it_raw() {
    let value = parsed(r#"{"next":null}"#);
    let fields = Fields::of(&value, "node", &["next"]).unwrap();
    assert_eq!(fields.name_or("next").unwrap(), None);
    assert!(!fields.has("next"));
    assert_eq!(fields.raw("next"), Some(&Value::Null));
    assert!(
        fields
            .required("next")
            .unwrap_err()
            .contains("needs \"next\"")
    );
}

#[test]
fn a_name_must_be_a_printable_non_empty_string() {
    assert!(name(&parsed("\"  \""), "id").unwrap_err().contains("empty"));
    assert!(
        name(&parsed("\"a\\nb\""), "id")
            .unwrap_err()
            .contains("control")
    );
    assert!(
        name(&parsed("3"), "id")
            .unwrap_err()
            .contains("must be a string")
    );
    assert_eq!(name(&parsed("\"charge\""), "id").unwrap(), "charge");
}

#[test]
fn a_whole_number_refuses_fractions_negatives_and_unsafe_sizes() {
    for wrong in ["1.5", "-1", "9007199254740992", "1e300", "\"3\"", "true"] {
        assert!(whole(&parsed(wrong), "n").is_err(), "{wrong}");
    }
    assert_eq!(whole(&parsed("9007199254740991"), "n").unwrap(), LARGEST);
    assert_eq!(whole(&parsed("0"), "n").unwrap(), 0);
}

#[test]
fn a_count_refuses_what_does_not_fit_in_32_bits() {
    assert!(
        count(&parsed("4294967296"), "n")
            .unwrap_err()
            .contains("at most")
    );
    assert_eq!(count(&parsed("4294967295"), "n").unwrap(), u32::MAX);
}

#[test]
fn a_time_may_be_negative_but_must_be_whole() {
    assert_eq!(time(&parsed("-5"), "at").unwrap(), -5);
    assert!(time(&parsed("1.25"), "at").is_err());
    assert!(time(&parsed("-9007199254740993"), "at").is_err());
}

#[test]
fn a_duration_is_milliseconds_or_a_spoken_duration() {
    assert_eq!(span(&parsed("250"), "d").unwrap(), 250);
    assert_eq!(span(&parsed("\"5m\""), "d").unwrap(), 300_000);
    assert!(
        span(&parsed("\"5 parsecs\""), "d")
            .unwrap_err()
            .starts_with("d:")
    );
    assert!(span(&parsed("-1"), "d").unwrap_err().contains("\"30s\""));
}

#[test]
fn a_flag_is_only_true_or_false() {
    assert!(flag(&parsed("1"), "fatal").is_err());
    assert!(flag(&parsed("true"), "fatal").unwrap());
}

#[test]
fn names_in_a_list_point_at_the_wrong_item() {
    let value = parsed(r#"{"branches":["a",2]}"#);
    let fields = Fields::of(&value, "node", &["branches"]).unwrap();
    let error = fields.names("branches").unwrap_err();
    assert!(error.contains("node.branches[1]"), "{error}");
}

#[test]
fn an_unknown_field_name_is_shown_short_and_without_control_characters() {
    let key = format!("x\n{}", "y".repeat(500));
    let value = Value::Object(vec![(key, Value::Null)]);
    let error = Fields::of(&value, "hello", &["run"]).err().unwrap();
    assert!(!error.contains('\n') && error.len() < 200, "{error}");
}

#[test]
fn an_optional_list_reads_empty_when_missing_or_null_and_a_value_may_be_null() {
    let value = parsed(r#"{"node":null}"#);
    let fields = Fields::of(&value, "ctx", &["node", "notes", "span", "marks"]).unwrap();
    assert_eq!(fields.names_or("notes"), Ok(Vec::new()));
    assert_eq!(fields.texts_or("notes"), Ok(Vec::new()));
    assert_eq!(fields.list_or("marks"), Ok(&[][..]));
    assert!(
        fields
            .names("notes")
            .unwrap_err()
            .contains("needs \"notes\"")
    );
    assert_eq!(fields.id("span"), Ok(String::new()));
    assert_eq!(fields.value("node"), Ok(Value::Null));
    assert!(
        fields
            .value("notes")
            .unwrap_err()
            .contains("null if it is empty")
    );
}

#[test]
fn an_id_may_be_empty_but_a_name_may_not_and_neither_may_be_too_long() {
    assert_eq!(id(&parsed(r#""""#), "trace"), Ok(String::new()));
    let long = Value::String("n".repeat(NAME_LIMIT + 1));
    assert!(name(&long, "node").unwrap_err().contains("shorten it"));
    assert!(id(&long, "trace").unwrap_err().contains("shorten it"));
}

#[test]
fn a_text_or_a_list_past_its_limit_is_refused() {
    let value = Value::Object(vec![(
        "block".into(),
        Value::String("b".repeat(TEXT_LIMIT + 1)),
    )]);
    let fields = Fields::of(&value, "hook result", &["block"]).unwrap();
    assert!(fields.text_or("block").unwrap_err().contains("shorten it"));
    let crowded = Value::Array(vec![Value::Null; LIST_LIMIT + 1]);
    assert!(list(&crowded, "items").unwrap_err().contains("send fewer"));
}

#[test]
fn attributes_are_named_once_each() {
    let value = Value::Object(vec![(
        "attributes".into(),
        Value::Object(vec![
            ("a".into(), Value::Number(1.0)),
            ("a".into(), Value::Number(2.0)),
        ]),
    )]);
    let fields = Fields::of(&value, "mark", &["attributes"]).unwrap();
    assert!(
        fields
            .attributes("attributes")
            .unwrap_err()
            .contains("twice")
    );
    let value = parsed(r#"{"attributes":[1]}"#);
    let fields = Fields::of(&value, "mark", &["attributes"]).unwrap();
    assert!(fields.attributes("attributes").is_err());
    let value = parsed(r#"{}"#);
    let fields = Fields::of(&value, "mark", &["attributes"]).unwrap();
    assert_eq!(fields.attributes("attributes"), Ok(Vec::new()));
}
