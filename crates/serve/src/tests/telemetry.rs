use super::{Channel, echo, open, parsed, status_of, text_of};
use json::Value;
use sdk::fields::{object, string};
use std::sync::Mutex;
use testkit::workflow;

const TRACED: &str = r#","listens":["PostStep"],"telemetry":{"endpoint":"https://collector.test/","headers":{"authorization":"Bearer secret"},"attributes":{"service.namespace":"shop"}}"#;

fn custom(trace: &str, parent: &str) -> Value {
    parsed(&format!(
        r#"{{"span":{{"trace":"{trace}","id":"00000000000000ab","parent":"{parent}","run":"t-1","workflow":"one","version":1,"work":{{"type":"custom","name":"channel.lookup","attributes":{{}}}},"marks":[],"start_ms":1,"end_ms":2,"error":null}}}}"#
    ))
}

fn asked_within(channel: &Channel, within: &Value, params: Value) -> Value {
    let id = channel.within("telemetry.span", params, Some(within));
    loop {
        let message = channel.read();
        if message.get("method").is_none() && message.get("id") == Some(&Value::Number(id as f64)) {
            return message;
        }
    }
}

#[test]
fn a_traced_run_posts_its_spans_and_the_channel_s_own_span_lands_under_the_hook() {
    let channel = open();
    channel.http.says(200, "{}", &[]);
    channel.http.says(200, "{}", &[]);
    channel.ready(TRACED, vec![workflow("one").step("only").build()]);
    let hook_span = Mutex::new(String::new());
    channel.request("run.start", parsed(r#"{"workflow":"one","run":"t-1"}"#));
    let said = loop {
        let message = channel.read();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            break Channel::answer_of(&message);
        };
        let asked = message.get("id").cloned();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        let Some(asked) = asked else { continue };
        if method == "hook.run" {
            let context = params.get("context").unwrap();
            let span = context.get("span").and_then(Value::as_str).unwrap();
            *hook_span.lock().unwrap() = span.to_string();
            let filed = asked_within(&channel, &asked, custom("", ""));
            assert_eq!(filed.get("result"), Some(&Value::Null), "{filed:?}");
            channel.reply(&asked, Ok(Value::Null));
            continue;
        }
        channel.reply(&asked, channel.steps(method, &params, &echo));
    };
    assert_eq!(status_of(&said), "completed", "{said:?}");
    let calls = channel.http.calls();
    let (url, headers, body) = calls.first().expect("the spans were not posted");
    assert_eq!(url, "https://collector.test/v1/traces");
    assert!(headers.contains(&("authorization".to_string(), "Bearer secret".to_string())));
    assert!(body.contains("channel.lookup"), "{body}");
    let parent = hook_span.into_inner().unwrap();
    assert!(!parent.is_empty());
    assert!(
        body.contains(&format!("\"parentSpanId\":\"{parent}\"")),
        "{body}"
    );
    assert!(calls.iter().any(|(url, _, _)| url.ends_with("/v1/metrics")));
}

#[test]
fn a_span_within_a_step_needs_its_own_trace_when_the_run_is_traced() {
    let channel = open();
    channel.http.says(200, "{}", &[]);
    channel.http.says(200, "{}", &[]);
    channel.ready(TRACED, vec![workflow("one").step("only").build()]);
    let refusal = Mutex::new(Value::Null);
    channel.request("run.start", parsed(r#"{"workflow":"one","run":"t-1"}"#));
    let said = loop {
        let message = channel.read();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            break Channel::answer_of(&message);
        };
        let Some(asked) = message.get("id").cloned() else {
            continue;
        };
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        if method == "step.run" {
            let answered = asked_within(&channel, &asked, custom("", ""));
            *refusal.lock().unwrap() = answered.get("error").cloned().unwrap();
            channel.reply(&asked, Ok(object(vec![("output", string("done"))])));
            continue;
        }
        let answer = match method {
            "hook.run" => Ok(Value::Null),
            _ => channel.steps(method, &params, &echo),
        };
        channel.reply(&asked, answer);
    };
    assert_eq!(status_of(&said), "completed", "{said:?}");
    let refusal = refusal.into_inner().unwrap();
    assert!(
        text_of(&refusal).contains("trace and parent"),
        "{refusal:?}"
    );
}

#[test]
fn an_endpoint_that_is_not_safe_is_refused_at_hello() {
    let channel = open();
    let said = channel.hello(r#","telemetry":{"endpoint":"http://collector.example"}"#);
    assert!(text_of(&said.unwrap_err()).contains("telemetry.endpoint"));
}
