use super::{Said, echo, fault, open, parsed, status_of, text_of};
use json::Value;
use sdk::workflow::Event;
use testkit::workflow::workflow;

fn refused(said: Said) -> String {
    text_of(&said.expect_err("the engine should refuse"))
}

fn nothing(_: &str, _: &Value) -> Said {
    Err(fault("nothing to serve"))
}

#[test]
fn an_unknown_method_is_refused_with_the_methods_the_engine_answers() {
    let channel = open();
    let said = refused(channel.call("run.explode", Value::Null, &nothing));
    assert!(
        said.contains("is unknown") && said.contains("run.start"),
        "{said}"
    );
}

#[test]
fn a_channel_that_speaks_another_protocol_is_told_to_use_the_matching_sdk() {
    let channel = open();
    let said = refused(channel.call("hello", parsed(r#"{"protocol":7}"#), &nothing));
    assert!(
        said.contains("protocol 7") && said.contains("speaks 1"),
        "{said}"
    );
}

#[test]
fn every_call_before_hello_is_refused() {
    let channel = open();
    let register = refused(channel.register(vec![workflow("a").step("b").build()]));
    assert!(register.contains("say hello first"), "{register}");
    let start = refused(channel.start(r#"{"workflow":"a"}"#, &echo));
    assert!(start.contains("say hello first"), "{start}");
}

#[test]
fn hello_is_said_once_and_answers_who_the_engine_is() {
    let channel = open();
    let welcome = channel.hello("").unwrap();
    let engine = welcome.get("engine").unwrap();
    assert_eq!(engine.get("name").and_then(Value::as_str), Some("demo"));
    assert_eq!(welcome.get("protocol"), Some(&Value::Number(1.0)));
    assert!(refused(channel.hello("")).contains("already"));
}

#[test]
fn hostile_params_are_refused_with_what_to_fix() {
    let channel = open();
    channel.ready("", vec![workflow("a").step("b").build()]);
    let cases = [
        ("run.start", "\"not an object\"", "JSON object"),
        (
            "run.start",
            r#"{"workflow":"a","extra":1}"#,
            "unknown field",
        ),
        ("run.start", r#"{"workflow":"a","run":"../etc"}"#, ". or .."),
        (
            "run.start",
            r#"{"workflow":"a","run":"a b"}"#,
            "only letters",
        ),
        ("run.start", r#"{"workflow":"a","version":0}"#, "at least 1"),
        ("run.resume", r#"{"run":"r\u0001"}"#, "only letters"),
        ("run.resume", r#"{"run":""}"#, "1 to 256"),
        ("run.query", r#"{"run":5}"#, "must be a text"),
        ("run.signal", r#"{"run":"r","name":""}"#, "name"),
        ("run.cancel", r#"{"run":"r","reason":7}"#, "reason"),
        ("workflow.register", r#"{"definitions":{}}"#, "definitions"),
        ("workflow.register", r#"{"definitions":[]}"#, "empty"),
    ];
    for (method, params, expected) in cases {
        let said = refused(channel.run_call(method, params, &echo));
        assert!(said.contains(expected), "{method} {params}: {said}");
    }
    let long = format!(r#"{{"run":"{}"}}"#, "r".repeat(300));
    assert!(refused(channel.run_call("run.resume", &long, &echo)).contains("1 to 256"));
}

#[test]
fn a_journal_conflict_comes_back_as_another_worker_advancing_the_run() {
    let channel = open();
    channel.ready("", vec![workflow("one").step("only").build()]);
    let serve = |method: &str, params: &Value| {
        if method == "journal.append" {
            let started = Event::WorkflowStarted {
                name: "one".to_string(),
                version: 1,
                input: Value::Null,
                given: None,
            };
            channel.journal.seed("j-1", vec![started]);
        }
        channel.steps(method, params, &echo)
    };
    let said = channel.call(
        "run.start",
        parsed(r#"{"workflow":"one","run":"j-1"}"#),
        &serve,
    );
    assert!(refused(said).contains("another worker"));
}

#[test]
fn a_step_answer_the_engine_cannot_read_is_a_failure_of_that_step() {
    let channel = open();
    channel.ready("", vec![workflow("one").step("only").build()]);
    let serve = |method: &str, params: &Value| match method {
        "step.run" => Ok(parsed(r#"{"output":1,"failure":{"message":"x"}}"#)),
        _ => channel.steps(method, params, &echo),
    };
    let said = channel.call(
        "run.start",
        parsed(r#"{"workflow":"one","run":"s-1"}"#),
        &serve,
    );
    assert_eq!(status_of(&said), "failed", "{said:?}");
    assert!(
        format!("{said:?}").contains("shape the engine does not read"),
        "{said:?}"
    );
}

#[test]
fn a_journal_that_skips_a_number_is_refused() {
    let channel = open();
    channel.ready("", vec![workflow("one").step("only").build()]);
    let serve = |method: &str, params: &Value| match method {
        "journal.read" => Ok(parsed(
            r#"[{"seq":2,"at":1,"event":{"type":"WorkflowStarted","name":"one","version":1,"input":null}}]"#,
        )),
        _ => channel.steps(method, params, &echo),
    };
    let said = channel.call("run.resume", parsed(r#"{"run":"g-1"}"#), &serve);
    assert!(refused(said).contains("numbered from 1"));
}
