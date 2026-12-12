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
