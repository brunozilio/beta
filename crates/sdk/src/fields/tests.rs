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
    let error = Fields::of(&parsed(r#"{"id":"a","id":"b"}"#), "node", &["id"])
        .err()
        .unwrap();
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
