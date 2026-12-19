use super::{echo, open, parsed, status_of, text_of};
use json::Value;
use sdk::workflow::{Event, Join, StepCall};
use std::sync::Mutex;
use testkit::workflow::{NOW_MS, workflow};
use wire::workflow::codec::put;

fn signalled() -> sdk::workflow::Definition {
    workflow("approve")
        .signal("approval", "approved", None)
        .next("ship")
        .step("ship")
        .build()
}

#[test]
fn a_registered_linear_workflow_runs_its_steps_through_the_channel_to_the_end() {
    let channel = open();
    channel.ready(
        "",
        vec![workflow("order").chain(&["charge", "ship"]).build()],
    );
    let seen = Mutex::new(Vec::new());
    let step = |call: &StepCall| {
        seen.lock()
            .unwrap()
            .push((call.node.clone(), call.input.clone(), call.key.clone()));
        echo(call)
    };
    let said = channel.start(
        r#"{"workflow":"order","run":"o-1","input":{"amount":5}}"#,
        &step,
    );
    assert_eq!(status_of(&said), "completed", "{said:?}");
    assert_eq!(
        said.unwrap().get("run").and_then(Value::as_str),
        Some("o-1")
    );
    let seen = seen.into_inner().unwrap();
    let nodes: Vec<&str> = seen.iter().map(|(node, _, _)| node.as_str()).collect();
    assert_eq!(nodes, ["charge", "ship"]);
    assert!(seen.iter().all(|(_, _, key)| !key.is_empty()));
    let events = channel.journal.events("o-1");
    assert!(matches!(
        events.last(),
        Some(Event::WorkflowCompleted { .. })
    ));
}

#[test]
fn workflow_register_answers_every_definition_the_connection_keeps() {
    let channel = open();
    channel.hello("").unwrap();
    let first = channel
        .register(vec![workflow("a").step("one").build()])
        .unwrap();
    let second = channel
        .register(vec![workflow("b").step("two").build()])
        .unwrap();
    assert_eq!(
        first,
        parsed(r#"{"registered":[{"name":"a","version":1}]}"#)
    );
    let names = second.get("registered").and_then(Value::as_array).unwrap();
    assert_eq!(names.len(), 2);
    let changed = workflow("a").chain(&["one", "two"]).build();
    let refused = channel.register(vec![changed]).unwrap_err();
    assert!(
        text_of(&refused).contains("raise the version"),
        "{refused:?}"
    );
}

#[test]
fn a_definition_that_does_not_check_is_refused_with_what_to_fix() {
    let channel = open();
    channel.hello("").unwrap();
    let broken = workflow("loose").step("one").next("missing").build();
    let refused = channel.register(vec![broken]).unwrap_err();
    assert!(text_of(&refused).contains("missing"), "{refused:?}");
}

#[test]
fn parallel_steps_are_asked_of_the_channel_at_the_same_time() {
    let channel = open();
    let fan = workflow("fan")
        .parallel("split", &["left", "right"], Join::All)
        .next("after")
        .step("left")
        .step("right")
        .step("after")
        .build();
    channel.ready("", vec![fan]);
    let id = channel.request(
        "run.start",
        parsed(r#"{"workflow":"fan","run":"f-1","input":null}"#),
    );
    let mut pending: Vec<(Value, StepCall)> = Vec::new();
    while pending.len() < 2 {
        let message = channel.read();
        let method = message.get("method").and_then(Value::as_str).unwrap();
        let params = message.get("params").cloned().unwrap();
        let asked = message.get("id").unwrap().clone();
        match channel.journaled(method, &params) {
            Some(said) => channel.reply(&asked, said),
            None => pending.push((asked, wire::workflow::codec::take(&params).unwrap())),
        }
    }
    let mut nodes: Vec<String> = pending.iter().map(|(_, call)| call.node.clone()).collect();
    nodes.sort();
    assert_eq!(nodes, ["left", "right"]);
    for (asked, call) in &pending {
        channel.reply(asked, Ok(put(&echo(call))));
    }
    let serve = |method: &str, params: &Value| channel.steps(method, params, &echo);
    let said = channel.until(id, &serve);
    assert_eq!(status_of(&said), "completed", "{said:?}");
}

#[test]
fn a_sleeping_run_parks_with_its_wake_and_resumes_once_the_time_comes() {
    let channel = open();
    let nap = workflow("nap")
        .sleep("rest", 1_000)
        .next("wake")
        .step("wake")
        .build();
    channel.ready("", vec![nap]);
    let said = channel.start(r#"{"workflow":"nap","run":"n-1"}"#, &echo);
    assert_eq!(status_of(&said), "parked", "{said:?}");
    let wake = said
        .unwrap()
        .get("outcome")
        .and_then(|outcome| outcome.get("wake"))
        .cloned();
    assert_eq!(wake, Some(Value::Number((NOW_MS + 1_000) as f64)));
    channel.clock.advance(1_000);
    let resumed = channel.run_call("run.resume", r#"{"run":"n-1"}"#, &echo);
    assert_eq!(status_of(&resumed), "completed", "{resumed:?}");
}

#[test]
fn a_signal_moves_a_parked_run_on_and_query_says_where_it_waits() {
    let channel = open();
    channel.ready("", vec![signalled()]);
    let said = channel.start(r#"{"workflow":"approve","run":"a-1"}"#, &echo);
    assert_eq!(status_of(&said), "parked");
    let status = channel
        .run_call("run.query", r#"{"run":"a-1"}"#, &echo)
        .unwrap();
    assert_eq!(status.get("phase").and_then(Value::as_str), Some("parked"));
    assert_eq!(
        status.get("workflow").and_then(Value::as_str),
        Some("approve")
    );
    let by = Mutex::new(Value::Null);
    let step = |call: &StepCall| {
        let signals = call
            .state
            .get("signals")
            .and_then(|signals| signals.get("approved"));
        *by.lock().unwrap() = signals.cloned().unwrap_or(Value::Null);
        echo(call)
    };
    let signal = r#"{"run":"a-1","name":"approved","payload":{"by":"ann"}}"#;
    let moved = channel.run_call("run.signal", signal, &step);
    assert_eq!(status_of(&moved), "completed", "{moved:?}");
    assert_eq!(by.into_inner().unwrap(), parsed(r#"{"by":"ann"}"#));
}

#[test]
fn a_cancelled_run_ends_cancelled() {
    let channel = open();
    channel.ready("", vec![signalled()]);
    channel
        .start(r#"{"workflow":"approve","run":"c-1"}"#, &echo)
        .unwrap();
    let cancel = r#"{"run":"c-1","reason":"no longer needed"}"#;
    let said = channel.run_call("run.cancel", cancel, &echo);
    assert_eq!(status_of(&said), "cancelled", "{said:?}");
    let asked = |event: &Event| matches!(event, Event::CancelRequested { .. });
    assert!(channel.journal.events("c-1").iter().any(asked));
}

#[test]
fn a_query_of_a_run_that_never_started_says_to_start_it() {
    let channel = open();
    channel.ready("", vec![signalled()]);
    let said = channel
        .run_call("run.query", r#"{"run":"nobody"}"#, &echo)
        .unwrap_err();
    assert!(text_of(&said).contains("start it first"), "{said:?}");
}

#[test]
fn a_breaker_store_the_channel_brings_is_asked_within_the_run() {
    let channel = open();
    let policy = sdk::workflow::Policy {
        breaker: Some(sdk::workflow::Breaker {
            key: "pay".to_string(),
            failures: 3,
            cooldown: 1_000,
        }),
        ..sdk::workflow::Policy::default()
    };
    let guarded = workflow("pay").step("charge").policy(policy).build();
    channel.ready(r#","breakers":true"#, vec![guarded]);
    let asked = Mutex::new(Vec::new());
    let serve = |method: &str, params: &Value| {
        asked.lock().unwrap().push(method.to_string());
        match method {
            "breaker.get" => Ok(parsed(r#"{"failures":0,"opened":null}"#)),
            "breaker.put" => Ok(Value::Null),
            _ => channel.steps(method, params, &echo),
        }
    };
    let said = channel.call(
        "run.start",
        parsed(r#"{"workflow":"pay","run":"p-1"}"#),
        &serve,
    );
    assert_eq!(status_of(&said), "completed", "{said:?}");
    assert!(
        asked
            .into_inner()
            .unwrap()
            .contains(&"breaker.get".to_string())
    );
}

#[test]
fn every_run_call_is_answered_with_the_run_and_its_outcome() {
    let channel = open();
    channel.ready("", vec![workflow("one").step("only").build()]);
    let said = channel
        .start(r#"{"workflow":"one","input":1}"#, &echo)
        .unwrap();
    let run = said.get("run").and_then(Value::as_str).unwrap();
    assert!(!run.is_empty());
    let output = said
        .get("outcome")
        .and_then(|outcome| outcome.get("output"))
        .cloned();
    assert_eq!(output, Some(parsed(r#"{"node":"only"}"#)));
}
