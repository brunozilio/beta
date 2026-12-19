use crate::otlp::encode;
use json::Value;
use sdk::{Mark, Span, Work};

fn found(span: &Value, key: &str) -> Value {
    let attributes = span.get("attributes").and_then(Value::as_array).unwrap();
    let found = attributes
        .iter()
        .find(|each| each.get("key") == Some(&Value::String(key.to_string())));
    found
        .and_then(|each| each.get("value"))
        .cloned()
        .unwrap_or(Value::Null)
}

fn own(conversation: &str) -> Span {
    Span {
        trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
        id: "b7ad6b7169203331".to_string(),
        parent: String::new(),
        conversation: conversation.to_string(),
        task: None,
        work: Work::Custom {
            name: "bucket.read".to_string(),
            attributes: vec![
                ("bucket.path".to_string(), Value::String("a/b".to_string())),
                ("bucket.bytes".to_string(), Value::Number(42.0)),
                ("bucket.ratio".to_string(), Value::Number(0.5)),
                ("bucket.hit".to_string(), Value::Bool(true)),
            ],
            events: vec![Mark {
                at_ms: 1_700_000_000_200,
                name: "retry".to_string(),
                attributes: vec![("attempt".to_string(), Value::Number(2.0))],
            }],
        },
        content: None,
        start_ms: 1_700_000_000_123,
        end_ms: 1_700_000_000_456,
        error: None,
    }
}

fn encoded(span: Span) -> Value {
    let payload = encode(&[span], &[]);
    let resource = &payload.get("resourceSpans").unwrap().as_array().unwrap()[0];
    let scope = &resource.get("scopeSpans").unwrap().as_array().unwrap()[0];
    scope.get("spans").unwrap().as_array().unwrap()[0].clone()
}

#[test]
fn a_channel_s_own_span_carries_its_name_attributes_and_events_as_given() {
    let span = encoded(own("0001-abc"));
    assert_eq!(
        span.get("name"),
        Some(&Value::String("bucket.read".to_string()))
    );
    assert_eq!(found(&span, "gen_ai.operation.name"), Value::Null);
    let text = |value: &str| Value::String(value.to_string());
    assert_eq!(
        found(&span, "bucket.path").get("stringValue"),
        Some(&text("a/b"))
    );
    assert_eq!(
        found(&span, "bucket.bytes").get("intValue"),
        Some(&text("42"))
    );
    assert_eq!(
        found(&span, "bucket.ratio").get("doubleValue"),
        Some(&Value::Number(0.5))
    );
    assert_eq!(
        found(&span, "bucket.hit").get("boolValue"),
        Some(&Value::Bool(true))
    );
    let events = span.get("events").and_then(Value::as_array).unwrap();
    assert_eq!(events[0].get("name"), Some(&text("retry")));
}

#[test]
fn a_span_outside_any_session_names_no_conversation() {
    let span = encoded(own(""));
    assert_eq!(found(&span, "gen_ai.conversation.id"), Value::Null);
    assert_ne!(
        found(&encoded(own("0001-abc")), "gen_ai.conversation.id"),
        Value::Null
    );
}
