use super::{Context, LIST_LIMIT, NAME_LIMIT, Wire, put, take};
use json::Value;
use sdk::workflow::hook::{Event as HookEvent, custom};
use sdk::workflow::{
    Breaker, Definition, Diff, Entry, Event, Failure, HookResult, Kind, Mark, Node, Outcome, Phase,
    Policy, Retry, Span, Status, StepCall, Tally, Token, Update, Waiting, Work,
};
use std::fmt::Debug;
use testkit::workflow::RecordingTracer;

fn round<T: Wire + PartialEq + Debug>(value: T) {
    let text = put(&value).to_json();
    let back: T = take(&json::parse(&text).unwrap()).unwrap();
    assert_eq!(back, value, "{text}");
}

fn refused<T: Wire + Debug>(text: &str) -> String {
    take::<T>(&json::parse(text).unwrap()).unwrap_err()
}

fn data(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn call() -> StepCall {
    StepCall {
        run: "order-7".into(),
        workflow: "checkout".into(),
        version: 3,
        node: "charge".into(),
        visit: 2,
        attempt: 1,
        key: "0123abcd".into(),
        input: data(r#"{"amount":12.5,"items":["a","b"]}"#),
        state: data(r#"{"input":{},"steps":{},"signals":{}}"#),
        timeout: Some(30_000),
        trace: "4bf92f3577b34da6a3ce929d0e0e4736".into(),
        span: "00f067aa0ba902b7".into(),
    }
}

#[test]
fn a_step_call_crosses_the_wire_unchanged_with_or_without_a_timeout_and_a_span() {
    round(call());
    round(StepCall {
        timeout: None,
        input: Value::Null,
        trace: String::new(),
        span: String::new(),
        ..call()
    });
}

#[test]
fn a_step_answers_an_output_or_a_failure_and_never_both() {
    round::<Result<Value, Failure>>(Ok(data(r#"{"id":"ch_1"}"#)));
    round::<Result<Value, Failure>>(Ok(Value::Null));
    round::<Result<Value, Failure>>(Err(Failure::fatal("card declined")));
    let both = refused::<Result<Value, Failure>>(r#"{"output":1,"failure":{"message":"x"}}"#);
    assert!(both.contains("either"), "{both}");
    assert!(refused::<Result<Value, Failure>>("{}").contains("either"));
}

#[test]
fn a_status_with_every_kind_of_waiting_crosses_the_wire_unchanged() {
    let waits = [
        Waiting::Ready,
        Waiting::Step,
        Waiting::Timer(1_700_000_000_000),
        Waiting::Signal("approved".into()),
        Waiting::Child("order-7/sub.1".into()),
        Waiting::Join,
    ];
    let tokens = waits.into_iter().enumerate().map(|(at, waiting)| Token {
        node: format!("n{at}"),
        visit: 1,
        attempt: u32::try_from(at).unwrap(),
        waiting,
    });
    for phase in [
        Phase::Running,
        Phase::Parked,
        Phase::Compensating,
        Phase::Completed,
        Phase::Failed,
        Phase::Cancelled,
    ] {
        round(Status {
            run: "order-7".into(),
            workflow: "checkout".into(),
            version: 1,
            phase,
            state: data(r#"{"input":{"a":1}}"#),
            tokens: tokens.clone().collect(),
            transitions: 42,
        });
    }
}

#[test]
fn every_hook_event_crosses_the_wire_unchanged() {
    let diff = Diff {
        added: vec!["steps.charge".into()],
        removed: vec![],
        changed: vec!["input.amount".into()],
    };
    for event in [
        HookEvent::RunStart { input: data("[1]") },
        HookEvent::PreStep {
            input: Value::Null,
            state: data(r#"{"steps":{}}"#),
        },
        HookEvent::PostStep {
            output: data(r#""ok""#),
        },
        HookEvent::StepError {
            failure: Failure::of_kind("timeout", "too slow"),
        },
        HookEvent::Transition {
            from: "a".into(),
            to: "b".into(),
            diff,
        },
        HookEvent::Parked {
            wake: Some(5),
            signals: vec!["approved".into()],
        },
        HookEvent::Parked {
            wake: None,
            signals: vec![],
        },
        HookEvent::Resumed { at: -1 },
        HookEvent::RunEnd {
            outcome: Outcome::Completed(data("{}")),
        },
        custom("Audit", data(r#"{"who":"ops"}"#)).unwrap(),
    ] {
        round(event);
    }
}

#[test]
fn a_custom_event_may_not_borrow_a_name_the_core_fires_or_have_none() {
    let fields = refused::<HookEvent>(r#"{"type":"RunEnd","input":1}"#);
    assert!(fields.contains("unknown field \"input\""), "{fields}");
    assert!(refused::<HookEvent>(r#"{"type":" ","input":1}"#).contains("must not be empty"));
    assert!(refused::<HookEvent>(r#"{"input":1}"#).contains("must be a string"));
}

#[test]
fn a_hook_result_and_each_update_cross_the_wire_unchanged() {
    round(HookResult::default());
    round(HookResult::block("over budget"));
    round(HookResult::note("masked the card"));
    for update in [
        Update::Input(data(r#"{"a":1}"#)),
        Update::Output(Value::Null),
        Update::Failure(Failure::fatal("stop")),
    ] {
        round(HookResult {
            block: None,
            update: Some(update),
            notes: vec!["one".into(), "two".into()],
        });
    }
}

#[test]
fn an_update_gives_exactly_one_replacement() {
    for text in [r#"{}"#, r#"{"input":1,"output":2}"#] {
        assert!(refused::<Update>(text).contains("exactly one"), "{text}");
    }
    let unknown = refused::<Update>(r#"{"state":1}"#);
    assert!(unknown.contains("unknown field \"state\""), "{unknown}");
}

#[test]
fn a_hook_context_travels_as_data_and_comes_back_with_the_callers_tracer() {
    let context = Context {
        run: "order-7".into(),
        workflow: "checkout".into(),
        version: 2,
        node: Some("charge".into()),
        visit: 1,
        attempt: 3,
        trace: "t".repeat(32),
        span: "s".repeat(16),
    };
    round(context.clone());
    round(Context {
        node: None,
        ..context.clone()
    });
    let tracer = RecordingTracer::new();
    let ctx = context.ctx(Some(&tracer));
    assert_eq!(Context::of(&ctx), context);
    ctx.span.record(span());
    let recorded = tracer.spans().remove(0);
    assert_eq!(recorded.parent, "s".repeat(16));
}

fn span() -> Span {
    Span {
        trace: String::new(),
        id: "b7ad6b7169203331".into(),
        parent: String::new(),
        run: "order-7".into(),
        workflow: "checkout".into(),
        version: 1,
        work: Work::Custom {
            name: "fraud.check".into(),
            attributes: vec![("score".into(), Value::Number(0.2))],
        },
        marks: vec![Mark {
            at_ms: 10,
            name: "scored".into(),
            attributes: vec![("by".into(), Value::String("model".into()))],
        }],
        start_ms: 5,
        end_ms: 20,
        error: None,
    }
}

#[test]
fn a_span_of_each_kind_of_work_crosses_the_wire_unchanged() {
    round(span());
    round(Span {
        work: Work::Run {
            call: "run.start".into(),
            outcome: "parked".into(),
        },
        marks: vec![],
        error: Some("journal refused".into()),
        ..span()
    });
    round(Span {
        work: Work::Step {
            node: "charge".into(),
            visit: 1,
            attempt: 2,
            key: "k".into(),
            outcome: "failed".into(),
        },
        ..span()
    });
}

#[test]
fn a_span_that_ends_before_it_starts_or_repeats_an_attribute_is_refused() {
    let mut value = put(&span());
    if let Value::Object(fields) = &mut value {
        fields.retain(|(key, _)| key != "end_ms");
        fields.push(("end_ms".into(), Value::Number(1.0)));
    }
    assert!(take::<Span>(&value).unwrap_err().contains("before"));
    let mut mark = data(r#"{"at_ms":1,"name":"m","attributes":{"a":1}}"#);
    if let Value::Object(fields) = &mut mark
        && let Some((_, Value::Object(attributes))) =
            fields.iter_mut().find(|(key, _)| key == "attributes")
    {
        attributes.push(("a".into(), Value::Number(2.0)));
    }
    let twice = take::<Mark>(&mark).unwrap_err();
    assert!(twice.contains("twice"), "{twice}");
    assert!(json::parse(r#"{"at_ms":1,"name":"m","attributes":{"a":1,"a":2}}"#).is_err());
}

#[test]
fn the_contracts_with_a_json_form_of_their_own_cross_through_it() {
    round(Definition {
        name: "checkout".into(),
        version: 1,
        start: "charge".into(),
        nodes: vec![Node {
            id: "charge".into(),
            kind: Kind::step(),
            next: None,
        }],
        max_transitions: 1000,
    });
    round(Entry {
        seq: 1,
        at: 7,
        event: Event::TimerFired { timer: "t1".into() },
    });
    round(vec![Event::WorkflowCancelled]);
    round(Outcome::Parked {
        wake: Some(9),
        signals: vec!["go".into()],
    });
    round(Policy {
        retry: Retry {
            max_attempts: 3,
            ..Retry::default()
        },
        breaker: Some(Breaker {
            key: "stripe".into(),
            failures: 5,
            cooldown: 60_000,
        }),
        ..Policy::default()
    });
    round(Tally {
        failures: 2,
        opened: Some(1_700_000_000_000),
    });
    round(Tally::default());
    round(Some(Diff::default()));
    round::<Option<Diff>>(None);
}

#[test]
fn hostile_input_is_refused_with_what_to_fix() {
    let base = put(&call()).to_json();
    let cases = [
        (
            base.replace("\"run\"", "\"extra\":1,\"run\""),
            "unknown field",
        ),
        (base.replace("\"visit\":2", "\"visit\":-2"), "whole number"),
        (base.replace("\"visit\":2", "\"visit\":2.5"), "whole number"),
        (
            base.replace("\"visit\":2", "\"visit\":\"2\""),
            "must be a number",
        ),
        (
            base.replace("\"visit\":2", "\"visit\":4294967296"),
            "at most",
        ),
        (
            base.replace("\"order-7\"", "\"or\\nder\""),
            "control character",
        ),
        (base.replace("\"order-7\"", "7"), "must be a string"),
        (base.replace("\"order-7\"", "\"\""), "must not be empty"),
        (
            base.replace(",\"input\":{\"amount\":12.5,\"items\":[\"a\",\"b\"]}", ""),
            "needs \"input\"",
        ),
        ("[]".to_string(), "JSON object"),
    ];
    for (text, said) in cases {
        let error = refused::<StepCall>(&text);
        assert!(error.contains(said), "{text}: {error}");
    }
    let long = base.replace(
        "\"order-7\"",
        &format!("\"{}\"", "r".repeat(NAME_LIMIT + 1)),
    );
    assert!(refused::<StepCall>(&long).contains("longer than"));
    let mut twice = put(&call());
    if let Value::Object(fields) = &mut twice {
        fields.push(("visit".into(), Value::Number(1.0)));
    }
    assert!(take::<StepCall>(&twice).unwrap_err().contains("twice"));
}

#[test]
fn a_list_longer_than_the_limit_is_refused_before_any_item_is_read() {
    let crowded = Value::Array(vec![Value::Null; LIST_LIMIT + 1]);
    let error = take::<Vec<Option<Diff>>>(&crowded).unwrap_err();
    assert!(error.contains("send fewer"), "{error}");
    let wrong = take::<Vec<Tally>>(&data(r#"[{"failures":1},{"failures":-1}]"#)).unwrap_err();
    assert!(wrong.starts_with("item 1: "), "{wrong}");
}

#[test]
fn an_unknown_phase_or_waiting_says_which_ones_exist() {
    assert!(refused::<Phase>(r#""done""#).contains("running, parked"));
    assert!(refused::<Waiting>(r#"{"type":"nap"}"#).contains("ready, step"));
    let extra = refused::<Waiting>(r#"{"type":"step","at":1}"#);
    assert!(extra.contains("unknown field \"at\""), "{extra}");
    assert!(refused::<Work>(r#"{"type":"job"}"#).contains("run, step or custom"));
}
