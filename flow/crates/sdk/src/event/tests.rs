use super::*;

fn every() -> Vec<Event> {
    let failure = Failure::of_kind("timeout", "slow");
    let input = json::parse(r#"{"a":[1,{"b":null}]}"#).unwrap();
    let mut all = first(&failure, &input);
    all.extend(middle(&failure, &input));
    all.extend(last(&failure, &input));
    all
}

fn first(failure: &Failure, input: &Value) -> Vec<Event> {
    let node = || "charge".to_string();
    vec![
        Event::WorkflowStarted {
            name: "order".to_string(),
            version: 3,
            input: input.clone(),
            given: None,
        },
        Event::WorkflowStarted {
            name: "order".to_string(),
            version: 3,
            input: input.clone(),
            given: Some(Value::Null),
        },
        Event::StepScheduled {
            node: node(),
            visit: 1,
            attempt: 2,
            key: "k".to_string(),
            input: Value::Null,
        },
        Event::StepCompleted {
            node: node(),
            visit: 1,
            attempt: 2,
            output: input.clone(),
        },
        Event::StepFailed {
            node: node(),
            visit: 1,
            attempt: 1,
            failure: failure.clone(),
        },
        Event::TimerScheduled {
            timer: "t1".to_string(),
            node: node(),
            visit: 1,
            cause: Cause::Retry,
            at: -4,
        },
        Event::TimerScheduled {
            timer: "t2".to_string(),
            node: node(),
            visit: 2,
            cause: Cause::Sleep,
            at: 9,
        },
        Event::TimerScheduled {
            timer: "t3".to_string(),
            node: node(),
            visit: 2,
            cause: Cause::Timeout,
            at: 9,
        },
    ]
}

fn middle(failure: &Failure, input: &Value) -> Vec<Event> {
    let node = || "charge".to_string();
    vec![
        Event::TimerFired {
            timer: "t1".to_string(),
        },
        Event::SignalReceived {
            name: "approved".to_string(),
            payload: input.clone(),
        },
        Event::SignalTaken {
            name: "approved".to_string(),
            node: node(),
            visit: 1,
        },
        Event::Transitioned {
            from: "a".to_string(),
            to: "b".to_string(),
        },
        Event::BranchStarted {
            node: node(),
            visit: 1,
            branch: "pack".to_string(),
        },
        Event::BranchJoined {
            node: node(),
            visit: 1,
            branch: "pack".to_string(),
        },
        Event::ChildStarted {
            node: node(),
            visit: 1,
            run: "r/c.1".to_string(),
            workflow: "ship".to_string(),
            version: 1,
            input: input.clone(),
        },
        Event::ChildFinished {
            node: node(),
            visit: 1,
            run: "r/c.1".to_string(),
            result: Ok(Value::Null),
        },
        Event::ChildFinished {
            node: node(),
            visit: 1,
            run: "r/c.1".to_string(),
            result: Err(failure.clone()),
        },
    ]
}

fn last(failure: &Failure, input: &Value) -> Vec<Event> {
    let node = || "charge".to_string();
    vec![
        Event::CompensationScheduled {
            node: node(),
            visit: 1,
            undo: "refund".to_string(),
            attempt: 1,
            key: "k".to_string(),
        },
        Event::CompensationCompleted {
            node: node(),
            visit: 1,
            undo: "refund".to_string(),
            attempt: 1,
        },
        Event::CompensationFailed {
            node: node(),
            visit: 1,
            undo: "refund".to_string(),
            attempt: 1,
            failure: failure.clone(),
        },
        Event::CancelRequested {
            reason: Some("asked".to_string()),
        },
        Event::CancelRequested { reason: None },
        Event::WorkflowCompleted {
            output: input.clone(),
        },
        Event::WorkflowFailed {
            failure: failure.clone(),
        },
        Event::WorkflowCancelled,
    ]
}

#[test]
fn reads_back_every_event_it_writes() {
    for event in every() {
        let text = event.to_json().to_json();
        let read = Event::from_json(&json::parse(&text).unwrap()).unwrap();
        assert_eq!(read, event, "{text}");
    }
}

#[test]
fn every_event_name_is_written_as_its_type() {
    let mut named: Vec<&str> = every().iter().map(Event::name).collect();
    named.dedup();
    assert_eq!(named, NAMES);
    let written = Event::WorkflowCancelled.to_json();
    assert_eq!(
        written.get("type").and_then(Value::as_str),
        Some("WorkflowCancelled")
    );
}

#[test]
fn only_the_three_last_events_end_a_run() {
    let ending: Vec<&str> = every()
        .iter()
        .filter(|e| e.ends())
        .map(Event::name)
        .collect();
    assert_eq!(
        ending,
        ["WorkflowCompleted", "WorkflowFailed", "WorkflowCancelled"]
    );
}

#[test]
fn reads_back_an_entry_with_its_sequence_and_time() {
    let entry = Entry {
        seq: 7,
        at: 1_700_000_000_123,
        event: Event::TimerFired {
            timer: "t".to_string(),
        },
    };
    let text = entry.to_json().to_json();
    assert_eq!(
        Entry::from_json(&json::parse(&text).unwrap()).unwrap(),
        entry
    );
}

#[test]
fn refuses_a_malformed_entry() {
    let wrong = [
        (
            r#"{"seq":0,"at":1,"event":{"type":"WorkflowCancelled"}}"#,
            "at least 1",
        ),
        (
            r#"{"seq":1,"event":{"type":"WorkflowCancelled"}}"#,
            "needs \"at\"",
        ),
        (r#"{"seq":1,"at":1}"#, "needs \"event\""),
        (
            r#"{"seq":1.5,"at":1,"event":{"type":"WorkflowCancelled"}}"#,
            "whole number",
        ),
        (
            r#"{"seq":1,"at":1,"event":{"type":"Nope"}}"#,
            "entry 1 has the type \"Nope\"",
        ),
        (
            r#"{"seq":1,"at":1,"event":{"type":"WorkflowCancelled"},"x":1}"#,
            "unknown field",
        ),
    ];
    for (text, expected) in wrong {
        let error = Entry::from_json(&json::parse(text).unwrap()).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}

#[test]
fn refuses_a_malformed_event_with_what_to_fix() {
    let wrong = [
        (r#"{}"#, "has the type nothing"),
        (r#"{"type":5}"#, "has the type 5"),
        (r#"{"type":"workflowstarted"}"#, "use one of"),
        (
            r#"{"type":"WorkflowStarted","name":"w","version":1}"#,
            "needs \"input\"",
        ),
        (
            r#"{"type":"WorkflowStarted","name":"w","version":0,"input":null}"#,
            "at least 1",
        ),
        (
            r#"{"type":"StepScheduled","node":"a","visit":0,"attempt":1,"key":"k","input":1}"#,
            "visit must be at least 1",
        ),
        (
            r#"{"type":"StepScheduled","node":"a","visit":1,"attempt":-1,"key":"k","input":1}"#,
            "whole number",
        ),
        (
            r#"{"type":"StepFailed","node":"a","visit":1,"attempt":1,"failure":"boom"}"#,
            "JSON object",
        ),
        (
            r#"{"type":"TimerScheduled","timer":"t","node":"a","visit":1,"cause":"nap","at":1}"#,
            "sleep, retry or timeout",
        ),
        (
            r#"{"type":"ChildFinished","node":"a","visit":1,"run":"r"}"#,
            "exactly one of",
        ),
        (
            r#"{"type":"ChildFinished","node":"a","visit":1,"run":"r","output":1,"failure":{"message":"m"}}"#,
            "exactly one of",
        ),
        (r#"{"type":"Transitioned","from":"a"}"#, "needs \"to\""),
        (
            r#"{"type":"CancelRequested","reason":3}"#,
            "must be a string",
        ),
        (
            r#"{"type":"WorkflowCancelled","output":1}"#,
            "unknown field \"output\"",
        ),
        (
            r#"{"type":"TimerFired","timer":"t\u0007"}"#,
            "control character",
        ),
    ];
    for (text, expected) in wrong {
        let error = Event::from_json(&json::parse(text).unwrap()).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}

#[test]
fn refuses_a_given_input_that_is_not_an_object_holding_only_the_input() {
    let wrong = [
        (
            r#"{"type":"WorkflowStarted","name":"w","version":1,"input":1,"given":{}}"#,
            "needs \"input\", the input as the channel gave it",
        ),
        (
            r#"{"type":"WorkflowStarted","name":"w","version":1,"input":1,"given":{"input":2,"x":1}}"#,
            "unknown field \"x\"",
        ),
        (
            r#"{"type":"WorkflowStarted","name":"w","version":1,"input":1,"given":3}"#,
            "given",
        ),
    ];
    for (text, expected) in wrong {
        let error = Event::from_json(&json::parse(text).unwrap()).unwrap_err();
        assert!(error.contains(expected), "{text}: {error}");
    }
}
