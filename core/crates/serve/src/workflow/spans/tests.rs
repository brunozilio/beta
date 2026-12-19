use super::filed;
use json::{Value, parse};
use sdk::workflow::SpanRef;
use testkit::workflow::RecordingTracer;

const SPAN: &str = r#"{"span":{"trace":"","id":"00000000000000ab","parent":"","run":"r","workflow":"w","version":1,"work":{"type":"custom","name":"lookup","attributes":{}},"marks":[],"start_ms":1,"end_ms":2,"error":null}}"#;

#[test]
fn a_span_without_ids_is_filed_under_the_current_span() {
    let tracer = RecordingTracer::new();
    let at = SpanRef {
        trace: "t1",
        id: "s1",
        tracer: Some(&tracer),
    };
    let said = filed("telemetry.span", &parse(SPAN).unwrap(), at, "hook.run");
    assert_eq!(said, Ok(Value::Null));
    let spans = tracer.spans();
    assert_eq!(
        (spans[0].trace.as_str(), spans[0].parent.as_str()),
        ("t1", "s1")
    );
}

#[test]
fn only_telemetry_span_is_served_and_it_is_read_strictly() {
    let at = SpanRef::default();
    assert!(filed("journal.read", &Value::Null, at, "step.run").is_err());
    let extra = parse(r#"{"span":{},"more":1}"#).unwrap();
    assert!(filed("telemetry.span", &extra, at, "step.run").is_err());
}
