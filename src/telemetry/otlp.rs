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
mod tests {
    use super::encode;
    use json::Value;
    use sdk::{Content, Span, Usage, Work};

    fn span(id: &str, parent: &str, work: Work, error: Option<&str>) -> Span {
        Span {
            trace: "0af7651916cd43dd8448eb211c80319c".to_string(),
            id: id.to_string(),
            parent: parent.to_string(),
            conversation: "0001-abc".to_string(),
            task: Some("ABC-1".to_string()),
            work,
            content: None,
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
            served: Some("claude-sonnet-20260101".to_string()),
            max_tokens: 8000,
            effort: "high".to_string(),
            cost: Some(0.5),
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
    fn a_generation_carries_what_langfuse_reads_without_content_unless_asked() {
        let payload = encode(&[span("00f067aa0ba902b7", "", chat(), None)], &[]);
        let model = &spans_of(&payload)[0];
        let attributes = [
            (
                "gen_ai.response.model",
                r#"{"stringValue":"claude-sonnet-20260101"}"#,
            ),
            ("gen_ai.request.max_tokens", r#"{"intValue":"8000"}"#),
            (
                "langfuse.observation.type",
                r#"{"stringValue":"generation"}"#,
            ),
            ("langfuse.session.id", r#"{"stringValue":"0001-abc"}"#),
            (
                "langfuse.trace.metadata.task_id",
                r#"{"stringValue":"ABC-1"}"#,
            ),
            (
                "langfuse.observation.usage_details",
                r#"{"stringValue":"{\"input\":20,\"output\":30,\"cache_read_input_tokens\":100}"}"#,
            ),
            (
                "langfuse.observation.model.parameters",
                r#"{"stringValue":"{\"max_tokens\":8000,\"effort\":\"high\"}"}"#,
            ),
            (
                "langfuse.observation.cost_details",
                r#"{"stringValue":"{\"total\":0.5}"}"#,
            ),
            ("gen_ai.input.messages", "null"),
        ];
        for (key, wanted) in attributes {
            assert_eq!(attribute(model, key).to_json(), wanted, "{key}");
        }
    }

    #[test]
    fn a_failed_tool_call_has_an_error_status_and_type() {
        let tool = Work::Tool {
            name: "Bash".to_string(),
            call: "toolu_9".to_string(),
        };
        let payload = encode(&[span("1", "2", tool, Some("tool_error"))], &[]);
        let failed = &spans_of(&payload)[0];
        assert_eq!(
            failed.get("status").map(Value::to_json).as_deref(),
            Some(r#"{"code":2,"message":"tool_error"}"#)
        );
        assert_eq!(
            attribute(failed, "gen_ai.tool.name").to_json(),
            r#"{"stringValue":"Bash"}"#
        );
        assert_eq!(
            attribute(failed, "error.type").to_json(),
            r#"{"stringValue":"tool_error"}"#
        );
        assert_eq!(
            attribute(failed, "gen_ai.tool.call.id").to_json(),
            r#"{"stringValue":"toolu_9"}"#
        );
        assert_eq!(
            attribute(failed, "langfuse.observation.type").to_json(),
            r#"{"stringValue":"tool"}"#
        );
    }

    #[test]
    fn content_goes_in_the_gen_ai_attributes_of_the_span() {
        let tool = Work::Tool {
            name: "Bash".to_string(),
            call: "toolu_9".to_string(),
        };
        let mut ran = span("1", "2", tool, None);
        ran.content = Some(Box::new(Content::Tool {
            arguments: json::parse(r#"{"command":"ls"}"#).unwrap(),
            result: "a.rs".to_string(),
        }));
        let payload = encode(&[ran], &[]);
        let sent = &spans_of(&payload)[0];
        assert_eq!(
            attribute(sent, "gen_ai.tool.call.arguments").to_json(),
            r#"{"stringValue":"{\"command\":\"ls\"}"}"#
        );
        assert_eq!(
            attribute(sent, "gen_ai.tool.call.result").to_json(),
            r#"{"stringValue":"a.rs"}"#
        );
        assert_eq!(attribute(sent, "langfuse.observation.input"), Value::Null);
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
