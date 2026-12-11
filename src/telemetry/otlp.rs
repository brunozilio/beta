use json::Value;
use sdk::{Span, Work};

const INTERNAL: f64 = 1.0;
const CLIENT: f64 = 3.0;
const ERROR: f64 = 2.0;
const NANOS: i64 = 1_000_000;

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
        input,
        output,
        usage,
        finish,
    } = work
    else {
        return;
    };
    attributes.push(string("gen_ai.provider.name", provider));
    attributes.push(string("gen_ai.request.model", model));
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
}

fn named(work: &Work) -> (&'static str, String, f64) {
    match work {
        Work::Agent { name } => ("invoke_agent", format!("invoke_agent {name}"), INTERNAL),
        Work::Chat { model, .. } => ("chat", format!("chat {model}"), CLIENT),
        Work::Tool { name } => ("execute_tool", format!("execute_tool {name}"), INTERNAL),
    }
}

fn attributes(span: &Span, operation: &str) -> Vec<Value> {
    let mut attributes = vec![
        string("gen_ai.operation.name", operation),
        string("gen_ai.conversation.id", &span.conversation),
    ];
    attributes.extend(
        span.task
            .iter()
            .map(|task| string(&sys::brand::fill("{name}.task.id"), task)),
    );
    match &span.work {
        Work::Agent { name } => attributes.push(string("gen_ai.agent.name", name)),
        Work::Tool { name } => attributes.push(string("gen_ai.tool.name", name)),
        Work::Chat { .. } => chat(&mut attributes, &span.work),
    }
    attributes.extend(span.error.iter().map(|kind| string("error.type", kind)));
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
    if span.error.is_some() {
        fields.push(("status", object(vec![("code", Value::Number(ERROR))])));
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
mod tests {
    use super::encode;
    use json::Value;
    use sdk::{Span, Usage, Work};

    fn span(id: &str, parent: &str, work: Work, error: Option<&str>) -> Span {
        Span {
            trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
            id: id.to_string(),
            parent: parent.to_string(),
            conversation: "0001-abc".to_string(),
            task: Some("ABC-1".to_string()),
            work,
            start_ms: 1_700_000_000_123,
            end_ms: 1_700_000_000_456,
            error: error.map(str::to_string),
        }
    }

    fn chat() -> Work {
        Work::Chat {
            provider: "claude".to_string(),
            model: "claude-sonnet".to_string(),
            input: 120,
            output: 30,
            usage: Box::new(Usage {
                cache_read: Some(100),
                credits: Some(0.25),
                ..Usage::default()
            }),
            finish: Some("tool_use".to_string()),
        }
    }

    fn attribute(span: &Value, key: &str) -> Value {
        let attributes = span.get("attributes").and_then(Value::as_array).unwrap();
        let found = attributes
            .iter()
            .find(|each| each.get("key") == Some(&Value::String(key.to_string())));
        found
            .and_then(|each| each.get("value"))
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn spans_of(payload: &Value) -> Vec<Value> {
        let resource = &payload.get("resourceSpans").unwrap().as_array().unwrap()[0];
        let scope = &resource.get("scopeSpans").unwrap().as_array().unwrap()[0];
        scope.get("spans").unwrap().as_array().unwrap().to_vec()
    }

    #[test]
    fn spans_carry_their_ids_parent_times_and_gen_ai_attributes() {
        let main = Work::Agent {
            name: "main".to_string(),
        };
        let spans = [
            span("b7ad6b7169203331", "", main, None),
            span("00f067aa0ba902b7", "b7ad6b7169203331", chat(), None),
        ];
        let payload = encode(&spans, &[]);
        let spans = spans_of(&payload);
        assert!(spans[0].get("parentSpanId").is_none());
        assert_eq!(
            spans[0].get("name").and_then(Value::as_str),
            Some("invoke_agent main")
        );
        let model = &spans[1];
        let fields = [
            ("traceId", "0af7651916cd43dd8448eb211c80319c"),
            ("spanId", "00f067aa0ba902b7"),
            ("parentSpanId", "b7ad6b7169203331"),
            ("name", "chat claude-sonnet"),
            ("startTimeUnixNano", "1700000000123000000"),
        ];
        for (key, wanted) in fields {
            assert_eq!(
                model.get(key).and_then(Value::as_str),
                Some(wanted),
                "{key}"
            );
        }
        assert_eq!(model.get("kind"), Some(&Value::Number(3.0)));
        let (task, credits) = (
            sys::brand::fill("{name}.task.id"),
            sys::brand::fill("{name}.usage.credits"),
        );
        let attributes = [
            ("gen_ai.operation.name", r#"{"stringValue":"chat"}"#),
            ("gen_ai.provider.name", r#"{"stringValue":"claude"}"#),
            ("gen_ai.request.model", r#"{"stringValue":"claude-sonnet"}"#),
            ("gen_ai.conversation.id", r#"{"stringValue":"0001-abc"}"#),
            (task.as_str(), r#"{"stringValue":"ABC-1"}"#),
            ("gen_ai.usage.input_tokens", r#"{"intValue":"120"}"#),
            ("gen_ai.usage.output_tokens", r#"{"intValue":"30"}"#),
            (
                "gen_ai.usage.cache_read.input_tokens",
                r#"{"intValue":"100"}"#,
            ),
            ("gen_ai.usage.cache_creation.input_tokens", "null"),
            (credits.as_str(), r#"{"doubleValue":0.25}"#),
            (
                "gen_ai.response.finish_reasons",
                r#"{"arrayValue":{"values":[{"stringValue":"tool_use"}]}}"#,
            ),
        ];
        for (key, wanted) in attributes {
            assert_eq!(attribute(model, key).to_json(), wanted, "{key}");
        }
    }

    #[test]
    fn a_failed_tool_call_has_an_error_status_and_type() {
        let tool = Work::Tool {
            name: "bash".to_string(),
        };
        let payload = encode(&[span("1", "2", tool, Some("tool_error"))], &[]);
        let failed = &spans_of(&payload)[0];
        assert_eq!(
            failed.get("status").map(Value::to_json).as_deref(),
            Some(r#"{"code":2}"#)
        );
        assert_eq!(
            attribute(failed, "gen_ai.tool.name").to_json(),
            r#"{"stringValue":"bash"}"#
        );
        assert_eq!(
            attribute(failed, "error.type").to_json(),
            r#"{"stringValue":"tool_error"}"#
        );
    }

    #[test]
    fn the_resource_names_the_service_and_carries_the_configured_attributes() {
        let given = [("team".to_string(), "payments".to_string())];
        let payload = encode(&[], &given).to_json();
        assert!(payload.contains(&sys::brand::fill(
            r#"{"key":"service.name","value":{"stringValue":"{name}"}}"#
        )));
        assert!(payload.contains(r#"{"key":"team","value":{"stringValue":"payments"}}"#));
        let renamed = [("service.name".to_string(), "beta-payments".to_string())];
        let payload = encode(&[], &renamed).to_json();
        assert!(!payload.contains(&sys::brand::fill(r#""stringValue":"{name}"}"#)));
    }
}
