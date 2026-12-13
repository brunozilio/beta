use super::super::tests::{answering, modern};
use super::*;
use testkit::Fixed;

#[test]
fn a_task_is_polled_until_it_completes_and_its_result_is_the_call_result() {
    let http = modern(&[
        r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-1","status":"working","pollIntervalMs":3000}}"#,
        r#"{"jsonrpc":"2.0","id":3,"error":{"code":-32601,"message":"Method not found"}}"#,
        r#"{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","taskId":"t-1","status":"working","pollIntervalMs":3000}}"#,
        r#"{"jsonrpc":"2.0","id":5,"result":{"resultType":"complete","taskId":"t-1","status":"completed","result":{"content":[{"type":"text","text":"Hello, Luca!"}],"isError":false}}}"#,
    ]);
    let front = answering(None);
    let clock = testkit::Bench::default();
    let person = Person {
        front: &front,
        clock: &clock,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let out = conn.call("hello", Value::Null, &person).unwrap();
    assert_eq!(out, "Hello, Luca!");
    let calls = http.calls.lock().unwrap();
    assert!(calls[1].2.contains(TASK_DECLARED));
    assert!(calls[2].2.contains(r#""method":"subscriptions/listen""#));
    assert!(calls[3].2.contains(r#""method":"tasks/get""#));
    assert!(calls[3].1.contains(&("Mcp-Name".into(), "t-1".into())));
    assert!(calls[4].2.contains(r#""method":"tasks/get""#));
    assert_eq!(calls.len(), 5);
    assert_eq!(clock.slept(), 3);
}

const STARTED: &str =
    r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-1","status":"working"}}"#;

fn listened(rest: &str) -> String {
    let ack = r#"{"jsonrpc":"2.0","method":"notifications/subscriptions/acknowledged","params":{"_meta":{"io.modelcontextprotocol/subscriptionId":3},"notifications":{"taskIds":["t-1"]}}}"#;
    format!("data: {ack}\n\n{rest}")
}

const DONE: &str = r#"data: {"jsonrpc":"2.0","method":"notifications/tasks","params":{"taskId":"t-1","status":"completed","result":{"content":[{"type":"text","text":"Hello, Luca!"}],"isError":false}}}

"#;

#[test]
fn a_task_whose_server_notifies_its_end_is_answered_without_polling() {
    let http = modern(&[STARTED, &listened(DONE)]);
    let front = answering(None);
    let clock = testkit::Bench::default();
    let person = Person {
        front: &front,
        clock: &clock,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let out = conn.call("hello", Value::Null, &person).unwrap();
    assert_eq!(out, "Hello, Luca!");
    let calls = http.calls.lock().unwrap();
    assert_eq!(calls.len(), 3);
    assert!(
        calls[2]
            .2
            .contains(r#""notifications":{"taskIds":["t-1"]}"#)
    );
    assert!(calls[2].2.contains(TASK_DECLARED));
    assert!(
        calls[2]
            .1
            .contains(&("Mcp-Method".into(), "subscriptions/listen".into()))
    );
    assert_eq!(clock.slept(), 0);
}

#[test]
fn a_quiet_window_is_checked_with_one_poll_and_the_task_is_listened_to_again() {
    let working = r#"{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","taskId":"t-1","status":"working"}}"#;
    let http = modern(&[STARTED, &listened(""), working, &listened(DONE)]);
    let front = answering(None);
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let out = conn.call("hello", Value::Null, &person).unwrap();
    assert_eq!(out, "Hello, Luca!");
    let calls = http.calls.lock().unwrap();
    let methods: Vec<bool> = calls
        .iter()
        .map(|call| call.2.contains("subscriptions/listen"))
        .collect();
    assert_eq!(methods, [false, false, true, false, true]);
}

#[test]
fn a_notice_about_another_task_or_one_not_acknowledged_is_not_taken() {
    let other = DONE.replace("t-1", "t-2");
    let http = modern(&[
        STARTED,
        &other,
        r#"{"jsonrpc":"2.0","id":4,"result":{"resultType":"complete","taskId":"t-1","status":"failed","statusMessage":"disk full"}}"#,
    ]);
    let front = answering(None);
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let error = conn.call("hello", Value::Null, &person).unwrap_err();
    assert_eq!(error, "the task t-1 failed: disk full");
}

const TASK_DECLARED: &str = r#""io.modelcontextprotocol/tasks":{}"#;

#[test]
fn a_task_that_needs_input_asks_the_person_once_and_sends_the_answer() {
    let http = modern(&[
        r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-1","status":"input_required","inputRequests":{"name":{"method":"elicitation/create","params":{"message":"Your name?","requestedSchema":{"type":"object","properties":{"name":{"type":"string"}}}}}}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete"}}"#,
        r#"{"jsonrpc":"2.0","id":4,"result":{"taskId":"t-1","status":"input_required","inputRequests":{"name":{"method":"elicitation/create","params":{}}}}}"#,
        r#"{"jsonrpc":"2.0","id":5,"result":{"taskId":"t-1","status":"failed","error":{"code":-32603,"message":"rate limited"}}}"#,
    ]);
    let front = answering(Some(&[&["Luca"]]));
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let error = conn.call("hello", Value::Null, &person).unwrap_err();
    assert_eq!(error, "the task t-1 failed: rate limited");
    let calls = http.calls.lock().unwrap();
    assert!(calls[2].2.contains(r#""method":"tasks/update""#));
    assert!(
        calls[2]
            .2
            .contains(r#""inputResponses":{"name":{"action":"accept","content":{"name":"Luca"}}}"#)
    );
    assert_eq!(front.asked.lock().unwrap().len(), 1);
}

#[test]
fn a_stopped_call_asks_the_server_to_cancel_its_task() {
    let http = modern(&[
        r#"{"jsonrpc":"2.0","id":2,"result":{"resultType":"task","taskId":"t-9","status":"working"}}"#,
        r#"{"jsonrpc":"2.0","id":3,"result":{"resultType":"complete"}}"#,
    ]);
    let mut front = answering(None);
    front.stopped = true;
    let person = Person {
        front: &front,
        clock: &Fixed,
        who: "docs",
    };
    let mut conn = Conn::open(&http, "https://mcp.test/mcp", &[]).unwrap();
    let error = conn.call("slow", Value::Null, &person).unwrap_err();
    assert!(error.contains("stopped") && error.contains("asked to cancel"));
    assert!(http.calls.lock().unwrap()[2].2.contains("tasks/cancel"));
}
