use super::{Telemetry, settings};
use testkit::Memory;

fn variable() -> Memory {
    let env = Memory::default();
    env.set_var("DD_API_KEY", "s3cret");
    env
}

fn read(text: &str) -> Result<Option<Telemetry>, String> {
    settings(Some(&json::parse(text).unwrap()), &variable())
}

#[test]
fn without_a_telemetry_entry_nothing_is_set_up() {
    assert_eq!(read(r#"{"model":"a:b"}"#), Ok(None));
    assert_eq!(read(r#"{"telemetry":null}"#), Ok(None));
    assert_eq!(settings(None, &variable()), Ok(None));
}

#[test]
fn the_entry_gives_the_address_the_headers_from_variables_and_the_attributes() {
    let read = read(
        r#"{"telemetry":{"endpoint":"http://localhost:4318/",
            "headers":{"dd-api-key":"$DD_API_KEY","x-team":"payments"},
            "attributes":{"team":"payments","repository":"billing"}}}"#,
    );
    let wanted = Telemetry {
        endpoint: "http://localhost:4318".to_string(),
        headers: vec![
            ("dd-api-key".to_string(), "s3cret".to_string()),
            ("x-team".to_string(), "payments".to_string()),
        ],
        attributes: vec![
            ("team".to_string(), "payments".to_string()),
            ("repository".to_string(), "billing".to_string()),
        ],
        content: false,
    };
    assert_eq!(read, Ok(Some(wanted)));
}

#[test]
fn a_plain_http_address_off_this_machine_or_a_missing_variable_is_refused() {
    let remote = read(r#"{"telemetry":{"endpoint":"http://collector.corp:4318"}}"#);
    assert!(remote.unwrap_err().contains("use https://"));
    assert!(read(r#"{"telemetry":{}}"#).is_err());
    let unset = read(r#"{"telemetry":{"endpoint":"https://otel.corp","headers":{"k":"$NOPE"}}}"#);
    assert!(unset.unwrap_err().contains("the NOPE variable"));
    let number = read(r#"{"telemetry":{"endpoint":"https://otel.corp","attributes":{"team":3}}}"#);
    assert!(number.unwrap_err().contains("telemetry.attributes.team"));
    let word = read(r#"{"telemetry":{"endpoint":"https://otel.corp","content":"yes"}}"#);
    assert!(word.unwrap_err().contains("telemetry.content"));
}

#[test]
fn content_is_sent_only_when_the_entry_turns_it_on() {
    let on = read(r#"{"telemetry":{"endpoint":"https://otel.corp","content":true}}"#);
    assert!(on.unwrap().unwrap().content);
    let off = read(r#"{"telemetry":{"endpoint":"https://otel.corp"}}"#);
    assert!(!off.unwrap().unwrap().content);
}
