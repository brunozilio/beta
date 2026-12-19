use super::*;
use json::Value;
use sdk::workflow::definition::json::{read, write};
use sdk::workflow::ports::{Breakers, Clock, Http, Journal, Random, StepCall, Steps};
use sdk::workflow::{Event, Failure, Join, Kind, Policy, Retry, Span, Tally, Tracer, Work};

fn call(node: &str) -> StepCall {
    StepCall {
        run: "r1".to_string(),
        workflow: "w".to_string(),
        version: 1,
        node: node.to_string(),
        visit: 1,
        attempt: 1,
        key: "k".to_string(),
        input: Value::Null,
        state: Value::Null,
        timeout: None,
        trace: String::new(),
        span: String::new(),
    }
}

#[test]
fn the_memory_journal_appends_only_at_the_expected_end() {
    let journal = MemoryJournal::new();
    let first = entries(vec![Event::WorkflowCancelled]);
    journal.append("r1", 0, &first).unwrap();
    let conflict = journal.append("r1", 0, &first).unwrap_err();
    assert!(conflict.contains("ends at 1, not 0"), "{conflict}");
    let misnumbered = journal.append("r1", 1, &first).unwrap_err();
    assert!(misnumbered.contains("numbered 2"), "{misnumbered}");
    assert_eq!(journal.read("r1").unwrap().len(), 1);
    assert_eq!(journal.read("other").unwrap(), Vec::new());
    assert_eq!(journal.appends(), [("r1".to_string(), 0, 1)]);
    assert_eq!(journal.runs(), ["r1"]);
}

#[test]
fn the_memory_journal_fails_once_when_told() {
    let journal = MemoryJournal::new();
    journal.seed("r1", vec![Event::WorkflowCancelled]);
    journal.fail_next("disk full");
    assert_eq!(journal.read("r1").unwrap_err(), "disk full");
    assert_eq!(journal.events("r1"), [Event::WorkflowCancelled]);
    assert_eq!(journal.entries("r1")[0].at, NOW_MS);
}

#[test]
fn scripted_steps_fail_the_times_asked_then_keep_answering() {
    let steps =
        ScriptedSteps::new().fails_then("charge", 2, Failure::new("busy"), Value::Bool(true));
    assert!(steps.run(&call("charge")).is_err());
    assert!(steps.run(&call("charge")).is_err());
    assert_eq!(steps.run(&call("charge")), Ok(Value::Bool(true)));
    assert_eq!(steps.run(&call("charge")), Ok(Value::Bool(true)));
    assert_eq!(steps.calls_to("charge").len(), 4);
    let unscripted = steps.run(&call("ship")).unwrap_err();
    assert!(unscripted.fatal && unscripted.message.contains("ship"));
    steps.cancel(&call("charge"), &Failure::new("late"));
    assert_eq!(steps.cancelled().len(), 1);
    assert_eq!(steps.calls().len(), 5);
}

#[test]
fn the_test_clock_moves_only_when_told() {
    let clock = TestClock::default();
    assert_eq!(clock.now_ms(), NOW_MS);
    clock.advance(5);
    clock.sleep(2);
    assert_eq!(clock.now_ms(), NOW_MS + 2_005);
    clock.set(1);
    assert_eq!(clock.now_ms(), 1);
    assert_eq!(clock.slept(), [2]);
}

#[test]
fn the_seeded_random_repeats_for_the_same_seed() {
    let one = SeededRandom::new(7);
    let two = SeededRandom::new(7);
    assert_eq!(one.token(12), two.token(12));
    assert_eq!(one.uuid(), two.uuid());
    assert_ne!(
        SeededRandom::new(8).token(12),
        SeededRandom::new(7).token(12)
    );
    let uuid = SeededRandom::new(1).uuid();
    assert_eq!(uuid.len(), 36);
    assert_eq!(&uuid[14..15], "4");
    let scripted = SeededRandom::new(1).with_fractions(&[0.25]);
    assert_eq!(scripted.fraction(), 0.25);
    assert!((0.0..1.0).contains(&scripted.fraction()));
}

#[test]
fn the_scripted_http_answers_in_order_and_records_calls() {
    let http = ScriptedHttp::new();
    http.says(200, "ok", &[("x", "y")]);
    http.fails("offline");
    assert_eq!(http.post("u", &[], "b").unwrap().body, "ok");
    assert_eq!(http.get("u", &[]).unwrap_err(), "offline");
    assert_eq!(http.get("u", &[]).unwrap_err(), "no scripted reply");
    assert_eq!(
        http.calls()[0],
        ("u".to_string(), Vec::new(), "b".to_string())
    );
    http.says(201, "chunk", &[]);
    let mut seen = Vec::new();
    let head = http
        .stream("u", &[], "", &mut |_, bytes| {
            seen.extend_from_slice(bytes);
            true
        })
        .unwrap();
    assert_eq!((head.status, seen.as_slice()), (201, b"chunk".as_slice()));
}

#[test]
fn the_recording_tracer_keeps_spans_and_counts_exports() {
    let tracer = RecordingTracer::new();
    tracer.record(Span {
        trace: "t".to_string(),
        id: "s".to_string(),
        parent: String::new(),
        run: "r".to_string(),
        workflow: "w".to_string(),
        version: 1,
        work: Work::Run {
            call: "start".to_string(),
            outcome: "parked".to_string(),
        },
        marks: Vec::new(),
        start_ms: 0,
        end_ms: 1,
        error: None,
    });
    tracer.export().unwrap();
    assert_eq!(tracer.spans().len(), 1);
    assert_eq!(tracer.exports(), 1);
}

#[test]
fn memory_breakers_keep_each_tally_by_key() {
    let breakers = MemoryBreakers::new();
    assert_eq!(breakers.get("k").unwrap(), Tally::default());
    let tally = Tally {
        failures: 2,
        opened: Some(5),
    };
    breakers.put("k", &tally).unwrap();
    assert_eq!(breakers.tally("k"), tally);
}

#[test]
fn the_draft_builds_a_definition_that_survives_json() {
    let definition = workflow("order")
        .version(2)
        .step("charge")
        .policy(Policy {
            retry: Retry {
                max_attempts: 3,
                ..Retry::default()
            },
            ..Policy::default()
        })
        .undo("refund")
        .on_error("notify")
        .next("fan")
        .parallel("fan", &["a"], Join::Any)
        .next("wait")
        .sleep("wait", 1_000)
        .signal("go", "approved", Some(5))
        .until("late", sdk::workflow::At::Time(9))
        .sub("child", "ship", 1)
        .branch("route", Vec::new(), Some("charge"))
        .max_transitions(10)
        .build();
    assert_eq!(definition.start, "charge");
    assert_eq!(
        definition.node("charge").unwrap().next.as_deref(),
        Some("fan")
    );
    let Kind::Step {
        policy,
        undo,
        on_error,
    } = &definition.node("charge").unwrap().kind
    else {
        panic!("charge is a step");
    };
    assert_eq!(policy.retry.max_attempts, 3);
    assert_eq!(
        (undo.as_deref(), on_error.as_deref()),
        (Some("refund"), Some("notify"))
    );
    let without_empty_branch = workflow("w").start("b").chain(&["a", "b"]).build();
    assert_eq!(without_empty_branch.nodes[0].next.as_deref(), Some("b"));
    assert_eq!(without_empty_branch.start, "b");
    assert_eq!(
        read(&write(&without_empty_branch)).unwrap(),
        without_empty_branch
    );
    assert_eq!(definition.max_transitions, 10);
}
