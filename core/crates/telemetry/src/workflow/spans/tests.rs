use super::encode;
use crate::workflow::otlp::MANY;
use json::Value;
use sdk::workflow::{Mark, Span, Work};

fn span(work: Work) -> Span {
    Span {
        trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
        id: "00f067aa0ba902b7".to_string(),
        parent: String::new(),
        run: "run-1".to_string(),
        workflow: "orders".to_string(),
        version: 3,
        work,
        marks: Vec::new(),
        start_ms: 1_000,
        end_ms: 1_250,
        error: None,
    }
}

fn step(outcome: &str) -> Work {
    Work::Step {
        node: "charge".to_string(),
        visit: 2,
        attempt: 3,
        key: "k-abc".to_string(),
        outcome: outcome.to_string(),
    }
}

fn first(spans: &[Span]) -> Value {
    let body = encode(spans, &[]);
    let resource = &body.get("resourceSpans").unwrap().as_array().unwrap()[0];
    let scope = &resource.get("scopeSpans").unwrap().as_array().unwrap()[0];
    scope.get("spans").unwrap().as_array().unwrap()[0].clone()
}

fn attribute(span: &Value, key: &str) -> Option<Value> {
    let list = span.get("attributes")?.as_array()?;
    let found = list
        .iter()
        .find(|each| each.get("key").and_then(Value::as_str) == Some(key))?;
    let value = found.get("value")?;
    value
        .get("stringValue")
        .or_else(|| value.get("intValue"))
        .cloned()
}

fn said(text: &str) -> Option<Value> {
    Some(Value::String(text.to_string()))
}

#[test]
fn a_call_that_advances_a_run_is_named_after_the_call() {
    let run = Work::Run {
        call: "resume".to_string(),
        outcome: "parked".to_string(),
    };
    let written = first(&[span(run)]);
    assert_eq!(written.get("name"), said("workflow.resume").as_ref());
    assert_eq!(written.get("kind"), Some(&Value::Number(1.0)));
    assert_eq!(attribute(&written, "workflow.name"), said("orders"));
    assert_eq!(attribute(&written, "workflow.version"), said("3"));
    assert_eq!(attribute(&written, "workflow.run.id"), said("run-1"));
    assert_eq!(attribute(&written, "workflow.run.call"), said("resume"));
    assert_eq!(attribute(&written, "workflow.run.outcome"), said("parked"));
    assert_eq!(
        written.get("startTimeUnixNano"),
        said("1000000000").as_ref()
    );
    assert!(written.get("parentSpanId").is_none());
    assert!(written.get("status").is_none());
}

#[test]
fn a_step_attempt_carries_its_node_visit_attempt_key_and_outcome() {
    let mut attempt = span(step("completed"));
    attempt.parent = "b7ad6b7169203331".to_string();
    let written = first(&[attempt]);
    assert_eq!(written.get("name"), said("step charge").as_ref());
    assert_eq!(
        written.get("parentSpanId"),
        said("b7ad6b7169203331").as_ref()
    );
    assert_eq!(attribute(&written, "workflow.step.node"), said("charge"));
    assert_eq!(attribute(&written, "workflow.step.visit"), said("2"));
    assert_eq!(attribute(&written, "workflow.step.attempt"), said("3"));
    assert_eq!(
        attribute(&written, "workflow.step.idempotency_key"),
        said("k-abc")
    );
    assert_eq!(
        attribute(&written, "workflow.step.outcome"),
        said("completed")
    );
}

#[test]
fn a_failed_span_has_an_error_status_and_type() {
    let mut failed = span(step("failed"));
    failed.error = Some("card declined ".repeat(500));
    let written = first(&[failed]);
    let status = written.get("status").unwrap();
    assert_eq!(status.get("code"), Some(&Value::Number(2.0)));
    let message = status.get("message").and_then(Value::as_str).unwrap();
    assert_eq!(message.chars().count(), 1_000);
    assert_eq!(attribute(&written, "error.type"), said("failed"));
    let mut custom = span(Work::Custom {
        name: "rate".to_string(),
        attributes: Vec::new(),
    });
    custom.error = Some("limit".to_string());
    assert_eq!(attribute(&first(&[custom]), "error.type"), said("_OTHER"));
}

#[test]
fn a_custom_span_keeps_its_name_and_attributes() {
    let custom = Work::Custom {
        name: "rate.limit".to_string(),
        attributes: vec![("bucket".to_string(), Value::String("eu".to_string()))],
    };
    let written = first(&[span(custom)]);
    assert_eq!(written.get("name"), said("rate.limit").as_ref());
    assert_eq!(attribute(&written, "bucket"), said("eu"));
    assert_eq!(attribute(&written, "workflow.name"), said("orders"));
}

#[test]
fn each_transition_mark_becomes_a_span_event() {
    let mut run = span(Work::Run {
        call: "start".to_string(),
        outcome: "completed".to_string(),
    });
    let diff = Value::Object(vec![("steps.charge".to_string(), Value::Bool(true))]);
    run.marks = vec![Mark {
        at_ms: 1_100,
        name: "transition".to_string(),
        attributes: vec![
            ("workflow.transition.to".to_string(), said("ship").unwrap()),
            ("workflow.transition.diff".to_string(), diff),
        ],
    }];
    let written = first(&[run]);
    let events = written.get("events").unwrap().as_array().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].get("name"), said("transition").as_ref());
    assert_eq!(events[0].get("timeUnixNano"), said("1100000000").as_ref());
    assert_eq!(
        attribute(&events[0], "workflow.transition.to"),
        said("ship")
    );
    assert_eq!(
        attribute(&events[0], "workflow.transition.diff"),
        said("{\"steps.charge\":true}")
    );
}

#[test]
fn attributes_and_events_past_the_bound_are_counted_not_sent() {
    let many: Vec<(String, Value)> = (0..MANY + 10)
        .map(|at| (format!("k{at}"), Value::Number(at as f64)))
        .collect();
    let mut custom = span(Work::Custom {
        name: "big".to_string(),
        attributes: many.clone(),
    });
    let mark = Mark {
        at_ms: 1,
        name: "m".to_string(),
        attributes: many,
    };
    custom.marks = vec![mark; MANY + 5];
    let written = first(&[custom]);
    let attributes = written.get("attributes").unwrap().as_array().unwrap();
    assert_eq!(attributes.len(), MANY);
    let dropped = written.get("droppedAttributesCount");
    assert_eq!(dropped, Some(&Value::Number(13.0)));
    let events = written.get("events").unwrap().as_array().unwrap();
    assert_eq!(events.len(), MANY);
    assert_eq!(written.get("droppedEventsCount"), Some(&Value::Number(5.0)));
    assert_eq!(
        events[0].get("droppedAttributesCount"),
        Some(&Value::Number(10.0))
    );
}
