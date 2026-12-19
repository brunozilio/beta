use super::*;

fn value_of(attribute: &Value) -> Value {
    attribute.get("value").cloned().unwrap()
}

#[test]
fn attribute_values_keep_their_json_kind() {
    let flag = value_of(&attributed("ok", &Value::Bool(true)));
    assert_eq!(flag.get("boolValue"), Some(&Value::Bool(true)));
    let whole = value_of(&attributed("n", &Value::Number(42.0)));
    assert_eq!(whole.get("intValue").and_then(Value::as_str), Some("42"));
    let half = value_of(&attributed("x", &Value::Number(0.5)));
    assert_eq!(half.get("doubleValue"), Some(&Value::Number(0.5)));
    let nested = Value::Object(vec![("a".to_string(), Value::Number(1.0))]);
    let written = value_of(&attributed("o", &nested));
    assert_eq!(
        written.get("stringValue").and_then(Value::as_str),
        Some("{\"a\":1}")
    );
}

#[test]
fn long_text_is_cut_to_the_bound() {
    let long = "é".repeat(TEXT * 2);
    let written = value_of(&string("k", &long));
    let kept = written.get("stringValue").and_then(Value::as_str).unwrap();
    assert_eq!(kept.chars().count(), TEXT);
}

#[test]
fn a_list_past_the_bound_keeps_the_first_and_counts_the_rest() {
    let given: Vec<(String, Value)> = (0..MANY + 3)
        .map(|at| (format!("k{at}"), Value::Number(at as f64)))
        .collect();
    let (kept, dropped) = listed(&given);
    assert_eq!((kept.len(), dropped), (MANY, 3));
}

#[test]
fn milliseconds_become_nanoseconds_and_never_go_below_zero() {
    assert_eq!(nanos(2).as_str(), Some("2000000"));
    assert_eq!(nanos(-5).as_str(), Some("0"));
    assert_eq!(
        nanos(i64::MAX).as_str(),
        Some(i64::MAX.to_string().as_str())
    );
}

#[test]
fn the_resource_names_the_service_unless_the_channel_did() {
    let resource = vec![
        ("service.name".to_string(), "orders".to_string()),
        ("team".to_string(), "payments".to_string()),
    ];
    let envelope = Envelope {
        resource: &resource,
        outer: "resourceSpans",
        inner: "scopeSpans",
        items: "spans",
    };
    let body = envelope.wrap(Vec::new()).to_json();
    assert_eq!(body.matches("service.name").count(), 1);
    assert!(body.contains("orders"));
    assert!(body.contains("service.version"));
    assert!(body.contains("payments"));
    assert!(body.contains(&format!("\"scope\":{{\"name\":\"{}\"", sys::brand::name())));
}
