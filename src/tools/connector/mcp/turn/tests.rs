use super::super::tests::{answering, modern};
use super::*;
use testkit::Fixed;

#[test]
fn a_call_that_needs_input_is_sent_again_with_the_answers_and_the_state_echoed() {
    let http = modern(&[
        r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"input_required","inputRequests":{"login":{"method":"elicitation/create","params":{"message":"GitHub user?","requestedSchema":{"type":"object","properties":{"name":{"type":"string"}},"required":["name"]}}}},"requestState":"blob"}}"#,
        r#"{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete","content":[{"type":"text","text":"hi octocat"}]}}"#,
    ]);
    let front = answering(Some(&[&["octocat"]]));
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let out = conn.call("greet", object(Vec::new()), &person).unwrap();
    assert_eq!(out, "hi octocat");
    let calls = http.calls.lock().unwrap();
    let retry = &calls[2].2;
    assert!(retry.contains(r#""name":"greet""#));
    assert!(retry.contains(
        r#""inputResponses":{"login":{"action":"accept","content":{"name":"octocat"}}}"#
    ));
    assert!(retry.contains(r#""requestState":"blob""#));
}

#[test]
fn an_unknown_result_type_is_refused() {
    let http = modern(&[r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"later"}}"#]);
    let front = answering(None);
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let error = conn.call("x", Value::Null, &person).unwrap_err();
    assert!(error.contains("type later"));
}
