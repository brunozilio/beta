use crate::workflow::otlp::{Envelope, MANY, cut, integer, listed, nanos, object, string, text};
use json::Value;
use sdk::workflow::{Mark, Span, Work};

const INTERNAL: f64 = 1.0;
const ERROR: f64 = 2.0;
const MESSAGE: usize = 1_000;
const OTHER: &str = "_OTHER";

fn named(work: &Work) -> String {
    match work {
        Work::Run { call, .. } => format!("workflow.{call}"),
        Work::Step { node, .. } => format!("step {node}"),
        Work::Custom { name, .. } => name.clone(),
    }
}

fn outcome(work: &Work) -> &str {
    match work {
        Work::Run { outcome, .. } | Work::Step { outcome, .. } => outcome,
        Work::Custom { .. } => "",
    }
}

fn worked(work: &Work) -> (Vec<Value>, usize) {
    let mut attributes = Vec::new();
    let mut said = |key: &str, value: &str| {
        if !value.is_empty() {
            attributes.push(string(key, value));
        }
    };
    match work {
        Work::Run { call, outcome } => {
            said("workflow.run.call", call);
            said("workflow.run.outcome", outcome);
        }
        Work::Step {
            node,
            visit,
            attempt,
            key,
            outcome,
        } => {
            said("workflow.step.node", node);
            said("workflow.step.idempotency_key", key);
            said("workflow.step.outcome", outcome);
            attributes.push(integer("workflow.step.visit", i64::from(*visit)));
            attributes.push(integer("workflow.step.attempt", i64::from(*attempt)));
        }
        Work::Custom {
            attributes: own, ..
        } => return listed(own),
    }
    (attributes, 0)
}

fn attributes(span: &Span) -> (Vec<Value>, usize) {
    let mut attributes = Vec::new();
    if !span.workflow.is_empty() {
        attributes.push(string("workflow.name", &span.workflow));
        attributes.push(integer("workflow.version", i64::from(span.version)));
    }
    if !span.run.is_empty() {
        attributes.push(string("workflow.run.id", &span.run));
    }
    if span.error.is_some() {
        let kind = outcome(&span.work);
        let kind = if kind.is_empty() { OTHER } else { kind };
        attributes.push(string("error.type", kind));
    }
    let (own, mut dropped) = worked(&span.work);
    let room = MANY.saturating_sub(attributes.len());
    dropped += own.len().saturating_sub(room);
    attributes.extend(own.into_iter().take(room));
    (attributes, dropped)
}

fn event(mark: &Mark) -> Value {
    let (attributes, dropped) = listed(&mark.attributes);
    let mut fields = vec![
        ("timeUnixNano", nanos(mark.at_ms)),
        ("name", text(&mark.name)),
        ("attributes", Value::Array(attributes)),
    ];
    if dropped > 0 {
        fields.push(("droppedAttributesCount", Value::Number(dropped as f64)));
    }
    object(fields)
}

fn span(span: &Span) -> Value {
    let (attributes, dropped) = attributes(span);
    let mut fields = vec![
        ("traceId", text(&span.trace)),
        ("spanId", text(&span.id)),
        ("name", text(&named(&span.work))),
        ("kind", Value::Number(INTERNAL)),
        ("startTimeUnixNano", nanos(span.start_ms)),
        ("endTimeUnixNano", nanos(span.end_ms)),
        ("attributes", Value::Array(attributes)),
    ];
    if !span.parent.is_empty() {
        fields.insert(2, ("parentSpanId", text(&span.parent)));
    }
    if dropped > 0 {
        fields.push(("droppedAttributesCount", Value::Number(dropped as f64)));
    }
    if !span.marks.is_empty() {
        let events = span.marks.iter().take(MANY).map(event).collect();
        fields.push(("events", Value::Array(events)));
    }
    let past = span.marks.len().saturating_sub(MANY);
    if past > 0 {
        fields.push(("droppedEventsCount", Value::Number(past as f64)));
    }
    if let Some(error) = &span.error {
        let status = object(vec![
            ("code", Value::Number(ERROR)),
            ("message", text(&cut(error, MESSAGE))),
        ]);
        fields.push(("status", status));
    }
    object(fields)
}

pub(crate) fn encode(spans: &[Span], resource: &[(String, String)]) -> Value {
    let envelope = Envelope {
        resource,
        outer: "resourceSpans",
        inner: "scopeSpans",
        items: "spans",
    };
    envelope.wrap(spans.iter().map(span).collect())
}

#[cfg(test)]
mod tests;
