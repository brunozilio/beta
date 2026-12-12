use super::content;
use json::Value;
use sdk::{Span, Usage, Work};

const INTERNAL: f64 = 1.0;
const CLIENT: f64 = 3.0;
const ERROR: f64 = 2.0;
const NANOS: i64 = 1_000_000;
const RELEASE: &str = env!("CARGO_PKG_VERSION");

fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn attribute(key: &str, value: Value) -> Value {
    object(vec![("key", text(key)), ("value", value)])
}

fn string(key: &str, value: &str) -> Value {
    attribute(key, object(vec![("stringValue", text(value))]))
}

fn number(key: &str, value: u64) -> Value {
    attribute(key, object(vec![("intValue", text(&value.to_string()))]))
}

fn decimal(key: &str, value: f64) -> Value {
    attribute(key, object(vec![("doubleValue", Value::Number(value))]))
}

fn encoded_json(key: &str, value: &Value) -> Value {
    string(key, &value.to_json())
}

fn counts(fields: &[(&str, Option<u64>)]) -> Value {
    let present = fields.iter().filter_map(|(key, count)| {
        count.map(|count| (key.to_string(), Value::Number(count as f64)))
    });
    Value::Object(present.collect())
}

fn usage_details(input: u64, output: u64, usage: &Usage) -> Value {
    let cached = usage.cache_read.unwrap_or(0) + usage.cache_write.unwrap_or(0);
    let fresh = usage.input.unwrap_or(input.saturating_sub(cached));
    counts(&[
        ("input", Some(fresh)),
        ("output", Some(output)),
        ("cache_read_input_tokens", usage.cache_read),
        ("cache_creation_input_tokens", usage.cache_write),
    ])
}

fn parameters(max_tokens: u64, effort: &str) -> Value {
    let mut fields = vec![("max_tokens".to_string(), Value::Number(max_tokens as f64))];
    if !effort.is_empty() {
        fields.push(("effort".to_string(), Value::String(effort.to_string())));
    }
    Value::Object(fields)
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
    attributes.extend(
        usage
            .credits
            .map(|credits| decimal(&sys::brand::fill("{name}.usage.credits"), credits)),
    );
    if let Some(finish) = finish {
        attributes.push(strings("gen_ai.response.finish_reasons", &[finish]));
    }
    let details = usage_details(*input, *output, usage);
    attributes.push(encoded_json("langfuse.observation.usage_details", &details));
    let chosen = parameters(*max_tokens, effort);
    attributes.push(encoded_json(
        "langfuse.observation.model.parameters",
        &chosen,
    ));
    if let Some(cost) = cost {
        let total = Value::Object(vec![("total".to_string(), Value::Number(*cost))]);
        attributes.push(encoded_json("langfuse.observation.cost_details", &total));
    }
}

fn named(work: &Work) -> (&'static str, String, f64) {
    match work {
        Work::Agent { name } => ("invoke_agent", format!("invoke_agent {name}"), INTERNAL),
        Work::Chat { model, .. } => ("chat", format!("chat {model}"), CLIENT),
        Work::Tool { name, .. } => ("execute_tool", format!("execute_tool {name}"), INTERNAL),
    }
}

fn observed(work: &Work) -> &'static str {
    match work {
        Work::Agent { .. } => "agent",
        Work::Chat { .. } => "generation",
        Work::Tool { .. } => "tool",
    }
}

fn attributes(span: &Span, operation: &str) -> Vec<Value> {
    let mut attributes = vec![
        string("gen_ai.operation.name", operation),
        string("gen_ai.conversation.id", &span.conversation),
        string("langfuse.session.id", &span.conversation),
        string("langfuse.observation.type", observed(&span.work)),
        string("langfuse.release", RELEASE),
    ];
    if let Some(task) = &span.task {
        attributes.push(string(&sys::brand::fill("{name}.task.id"), task));
        attributes.push(string("langfuse.trace.metadata.task_id", task));
    }
    match &span.work {
        Work::Agent { name } => attributes.push(string("gen_ai.agent.name", name)),
        Work::Tool { name, call } => {
            attributes.push(string("gen_ai.tool.name", name));
            attributes.push(string("gen_ai.tool.call.id", call));
        }
        Work::Chat { .. } => chat(&mut attributes, &span.work),
    }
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

fn nanos(ms: i64) -> Value {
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
    if let Some(kind) = &span.error {
        let status = object(vec![
            ("code", Value::Number(ERROR)),
            ("message", text(kind)),
        ]);
        fields.push(("status", status));
    }
    object(fields)
}

pub fn encode(spans: &[Span], resource: &[(String, String)]) -> Value {
    let named = resource.iter().any(|(key, _)| key == "service.name");
    let service = (!named).then(|| string("service.name", sys::brand::name()));
    let given = resource.iter().map(|(key, value)| string(key, value));
    let resource = object(vec![(
        "attributes",
        Value::Array(service.into_iter().chain(given).collect()),
    )]);
    let scope = object(vec![
        ("scope", object(vec![("name", text(sys::brand::name()))])),
        ("spans", Value::Array(spans.iter().map(span).collect())),
    ]);
    let resource_spans = object(vec![
        ("resource", resource),
        ("scopeSpans", Value::Array(vec![scope])),
    ]);
    object(vec![("resourceSpans", Value::Array(vec![resource_spans]))])
}

#[cfg(test)]
mod tests;
