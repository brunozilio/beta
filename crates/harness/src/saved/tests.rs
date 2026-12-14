use super::Saved;
use json::Value;

fn loaded(text: &str) -> Saved {
    Saved::load(json::parse(text).ok().as_ref())
}

#[test]
fn a_missing_file_is_an_empty_configuration() {
    assert_eq!(Saved::load(None), Saved::default());
}

#[test]
fn a_pinned_model_and_effort_are_used_but_never_written() {
    let mut saved = loaded(r#"{"model":"lines:m1","effort":"high"}"#);
    saved.pin("lines:m2", "low");
    saved.pin("lines:m3", "max");
    assert_eq!(
        (saved.model.as_str(), saved.effort.as_str()),
        ("lines:m3", "max")
    );
    let value = saved.value();
    assert_eq!(value.get("model").and_then(Value::as_str), Some("lines:m1"));
    assert_eq!(value.get("effort").and_then(Value::as_str), Some("high"));
}

#[test]
fn what_is_saved_is_what_loads_including_the_sections_the_core_does_not_read() {
    let text = r#"{"model":"lines:m1","effort":"high","providers":{"lines":{"base_url":"http://local"}},
            "settings":{"lines":{"api":"http://local"}},
            "hooks":[{"on":"stop","command":"make check"}],
            "telemetry":{"endpoint":"http://localhost:4318"}}"#;
    let saved = loaded(text);
    let again = Saved::load(Some(&saved.value()));
    assert_eq!(again, saved);
    let written = saved.value().to_json();
    for kept in [
        "make check",
        "localhost:4318",
        "\"api\":\"http://local\"",
        "base_url",
    ] {
        assert!(written.contains(kept), "{written}");
    }
}

#[test]
fn the_sections_are_left_out_when_absent_and_read_back_as_written() {
    let saved = loaded(r#"{"reminders":{"verify":false}}"#);
    assert!(
        saved
            .value()
            .to_json()
            .contains(r#""reminders":{"verify":false}"#)
    );
    let empty = Saved::default().value().to_json();
    assert!(
        !empty.contains("reminders") && !empty.contains("providers"),
        "{empty}"
    );
    let saved = loaded(r#"{"meter":false}"#);
    assert_eq!(saved.section("meter"), Some(&Value::Bool(false)));
}

#[test]
fn a_section_can_be_replaced_or_removed_but_not_one_the_core_keeps() {
    let mut saved = loaded(r#"{"model":"lines:m1","lsp":{"java":{"command":"jdtls"}}}"#);
    let declined = json::parse(r#"["java"]"#).unwrap();
    saved.set_section("lsp_declined", Some(declined)).unwrap();
    saved.set_section("lsp", None).unwrap();
    let again = Saved::load(Some(&saved.value()));
    assert_eq!(again.section("lsp"), None);
    assert_eq!(
        again.section("lsp_declined").map(Value::to_json),
        Some(r#"["java"]"#.to_string())
    );
    assert!(saved.set_section("model", None).is_err());
}
