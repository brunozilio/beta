mod custom;

use super::content;
use json::Value;
use sdk::{Retry, Span, Work};

const INTERNAL: f64 = 1.0;
const CLIENT: f64 = 3.0;
const ERROR: f64 = 2.0;
const NANOS: i64 = 1_000_000;
const MESSAGE: usize = 1_000;
const RELEASE: &str = env!("CARGO_PKG_VERSION");

pub(crate) fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

pub(crate) fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

pub(crate) fn attribute(key: &str, value: Value) -> Value {
    object(vec![("key", text(key)), ("value", value)])
}

pub(crate) fn string(key: &str, value: &str) -> Value {
    attribute(key, object(vec![("stringValue", text(value))]))
}

fn number(key: &str, value: u64) -> Value {
    attribute(key, object(vec![("intValue", text(&value.to_string()))]))
}

fn decimal(key: &str, value: f64) -> Value {
    attribute(key, object(vec![("doubleValue", Value::Number(value))]))
}

fn encoded_json(key: &str, fields: Vec<(&str, Value)>) -> Value {
    string(key, &object(fields).to_json())
}

fn strings(key: &str, values: &[&str]) -> Value {
    let each = |value: &&str| object(vec![("stringValue", text(value))]);
    let list = object(vec![(
        "values",
        Value::Array(values.iter().map(each).collect()),
    )]);
    attribute(key, object(vec![("arrayValue", list)]))
}

fn chat(attributes: &mut Vec<Value>, work: &Work) {
    let Work::Chat {
        provider,
        model,
        served,
        input,
        output,
        usage,
        finish,
        max_tokens,
        effort,
        cost,
        ..
    } = work
    else {
        return;
    };
    attributes.push(string("gen_ai.provider.name", provider));
    attributes.push(string("gen_ai.request.model", model));
    attributes.extend(
        served
            .iter()
            .map(|served| string("gen_ai.response.model", served)),
    );
    attributes.push(number("gen_ai.request.max_tokens", *max_tokens));
    attributes.push(number("gen_ai.usage.input_tokens", *input));
    attributes.push(number("gen_ai.usage.output_tokens", *output));
    let cached = [
        ("gen_ai.usage.cache_read.input_tokens", usage.cache_read),
        (
            "gen_ai.usage.cache_creation.input_tokens",
            usage.cache_write,
        ),
    ];
    for (key, count) in cached {
        attributes.extend(count.map(|count| number(key, count)));
    }
    if let Some(finish) = finish {
        attributes.push(strings("gen_ai.response.finish_reasons", &[finish]));
    }
    if !effort.is_empty() {
        let chosen = vec![("effort", text(effort))];
        attributes.push(encoded_json(
            "langfuse.observation.model.parameters",
            chosen,
        ));
    }
    if let Some(cost) = cost {
        let total = vec![("total", Value::Number(*cost))];
        attributes.push(encoded_json("langfuse.observation.cost_details", total));
    }
    if let Some(credits) = usage.credits {
        attributes.push(decimal("langfuse.observation.metadata.credits", credits));
    }
}

fn named(work: &Work) -> (&'static str, String, f64) {
    match work {
        Work::Agent { name } => ("invoke_agent", format!("invoke_agent {name}"), INTERNAL),
        Work::Chat { model, .. } => ("chat", format!("chat {model}"), CLIENT),
        Work::Tool { name, .. } => ("execute_tool", format!("execute_tool {name}"), INTERNAL),
        Work::Custom { name, .. } => ("", name.clone(), INTERNAL),
    }
}

fn attributes(span: &Span, operation: &str) -> Vec<Value> {
    let mut attributes = Vec::new();
    if !operation.is_empty() {
        attributes.push(string("gen_ai.operation.name", operation));
    }
    if !span.conversation.is_empty() {
        attributes.push(string("gen_ai.conversation.id", &span.conversation));
    }
    if let Some(task) = &span.task {
        attributes.push(string("langfuse.trace.metadata.task_id", task));
    }
    match &span.work {
        Work::Agent { name } => attributes.push(string("gen_ai.agent.name", name)),
        Work::Tool { name, call } => {
            attributes.push(string("gen_ai.tool.name", name));
            attributes.push(string("gen_ai.tool.call.id", call));
        }
        Work::Chat { .. } => chat(&mut attributes, &span.work),
        Work::Custom {
            attributes: own, ..
        } => attributes.extend(custom::attributes(own)),
    }
    attributes.extend(retried(retries(&span.work)));
    attributes.extend(span.error.iter().map(|kind| string("error.type", kind)));
    if let Some(sent) = &span.content {
        let finish = match &span.work {
            Work::Chat { finish, .. } => finish.as_deref(),
            _ => None,
        };
        let pairs = content::attributes(sent, finish);
        attributes.extend(pairs.iter().map(|(key, value)| string(key, value)));
    }
    attributes
}

pub(crate) fn nanos(ms: i64) -> Value {
    text(&ms.saturating_mul(NANOS).max(0).to_string())
}

fn span(span: &Span) -> Value {
    let (operation, name, kind) = named(&span.work);
    let mut fields = vec![
        ("traceId", text(&span.trace)),
        ("spanId", text(&span.id)),
        ("name", text(&name)),
        ("kind", Value::Number(kind)),
        ("startTimeUnixNano", nanos(span.start_ms)),
        ("endTimeUnixNano", nanos(span.end_ms)),
        ("attributes", Value::Array(attributes(span, operation))),
    ];
    if !span.parent.is_empty() {
        fields.insert(2, ("parentSpanId", text(&span.parent)));
    }
    let retries = retries(&span.work);
    if !retries.is_empty() {
        fields.push(("events", events(retries)));
    }
    if let Work::Custom { events: marks, .. } = &span.work
        && !marks.is_empty()
    {
        fields.push(("events", custom::events(marks)));
    }
    if let Some(kind) = &span.error {
        let status = object(vec![
            ("code", Value::Number(ERROR)),
            ("message", text(&explained(&span.work, kind))),
        ]);
        fields.push(("status", status));
    }
    object(fields)
}

fn explained(work: &Work, kind: &str) -> String {
    match work {
        Work::Chat {
            refusal: Some(message),
            ..
        } if !message.trim().is_empty() => cut(message),
        _ => kind.to_string(),
    }
}

fn cut(message: &str) -> String {
    message.chars().take(MESSAGE).collect()
}

fn retries(work: &Work) -> &[Retry] {
    match work {
        Work::Chat { retries, .. } => retries,
        _ => &[],
    }
}

fn retried(retries: &[Retry]) -> Option<Value> {
    let lines: Vec<String> = retries
        .iter()
        .map(|retry| format!("{}: {}", retry.kind, cut(&retry.message)))
        .collect();
    let joined = lines.join("\n");
    (!lines.is_empty()).then(|| string("langfuse.observation.metadata.retries", &joined))
}

fn events(retries: &[Retry]) -> Value {
    let event = |retry: &Retry| {
        let attributes = vec![
            string("exception.type", &retry.kind),
            string("exception.message", &cut(&retry.message)),
        ];
        object(vec![
            ("timeUnixNano", nanos(retry.at_ms)),
            ("name", text("exception")),
            ("attributes", Value::Array(attributes)),
        ])
    };
    Value::Array(retries.iter().map(event).collect())
}

pub(crate) fn resource(resource: &[(String, String)]) -> Value {
    let given = |wanted: &str| resource.iter().any(|(key, _)| key == wanted);
    let own = [
        ("service.name", sys::brand::name()),
        ("service.version", RELEASE),
    ];
    let defaults = own
        .into_iter()
        .filter(|(key, _)| !given(key))
        .map(|(key, value)| string(key, value));
    let chosen = resource.iter().map(|(key, value)| string(key, value));
    object(vec![(
        "attributes",
        Value::Array(defaults.chain(chosen).collect()),
    )])
}

pub(crate) fn library() -> Value {
    object(vec![
        ("name", text(sys::brand::name())),
        ("version", text(RELEASE)),
    ])
}

pub fn encode(spans: &[Span], resource: &[(String, String)]) -> Value {
    let scope = object(vec![
        ("scope", library()),
        ("spans", Value::Array(spans.iter().map(span).collect())),
    ]);
    let resource_spans = object(vec![
        ("resource", self::resource(resource)),
        ("scopeSpans", Value::Array(vec![scope])),
    ]);
    object(vec![("resourceSpans", Value::Array(vec![resource_spans]))])
}

#[cfg(test)]
mod tests;
