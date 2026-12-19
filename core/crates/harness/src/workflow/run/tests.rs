use crate::workflow::testing::{Gate, Oracle, RUN, Rig, begin, number, settle, text};
use crate::workflow::{Run, Start};
use json::Value;
use sdk::workflow::idempotency::key;
use sdk::workflow::{
    Breaker, Cause, Condition, Event, Failure, Join, Op, Outcome, Phase, Policy, Retry, Steps,
    Waiting,
};
use std::sync::Arc;
use testkit::workflow::{NOW_MS, ScriptedSteps, SeededRandom, workflow};

fn retrying(max_attempts: u32, jitter: f64) -> Policy {
    Policy {
        retry: Retry {
            max_attempts,
            initial: 1_000,
            factor: 2.0,
            max: 60_000,
            jitter,
        },
        ..Policy::default()
    }
}

fn completed(outcome: &Outcome) -> &Value {
    match outcome {
        Outcome::Completed(output) => output,
        other => panic!("the run should complete, not {other:?}"),
    }
}

fn failed(outcome: &Outcome) -> &Failure {
    match outcome {
        Outcome::Failed(failure) => failure,
        other => panic!("the run should fail, not {other:?}"),
    }
}

#[test]
fn a_linear_run_passes_each_output_to_the_next_step_and_completes() {
    let rig = Rig::new(vec![workflow("line").chain(&["a", "b"]).build()]);
    let steps = ScriptedSteps::new()
        .returns("a", text("A"))
        .returns("b", text("B"));
    let started = begin(&rig.run(&steps), "line", number(1.0)).unwrap();
    assert_eq!(started.run, RUN);
    assert_eq!(started.outcome, Outcome::Completed(text("B")));
    assert_eq!(steps.calls_to("a")[0].input, number(1.0));
    assert_eq!(steps.calls_to("b")[0].input, text("A"));
    assert_eq!(steps.calls_to("a")[0].key, key(RUN, "a", 1, 1));
    assert_eq!(rig.names(RUN).first(), Some(&"WorkflowStarted"));
    assert_eq!(rig.names(RUN).last(), Some(&"WorkflowCompleted"));
}

#[test]
fn a_start_without_a_run_id_draws_one_and_takes_the_latest_version() {
    let one = workflow("line").step("a").build();
    let two = workflow("line").version(2).step("b").build();
    let rig = Rig::new(vec![one, two]);
    let steps = Oracle::echo();
    let started = rig
        .run(&steps)
        .start(Start {
            workflow: "line".to_string(),
            version: None,
            run: None,
            input: Value::Null,
        })
        .unwrap();
    assert_eq!(started.run.len(), 36);
    assert_eq!(steps.ran(), ["b"]);
    let Event::WorkflowStarted { version, .. } = &rig.journal.events(&started.run)[0] else {
        panic!("the journal begins with WorkflowStarted");
    };
    assert_eq!(*version, 2);
}

#[test]
fn a_failed_attempt_is_retried_after_the_delay_drawn_and_recorded() {
    let def = workflow("pay")
        .step("charge")
        .policy(retrying(3, 0.5))
        .build();
    let mut rig = Rig::new(vec![def]);
    rig.random = SeededRandom::new(1).with_fractions(&[1.0]);
    let steps = ScriptedSteps::new().fails_then("charge", 1, Failure::new("busy"), text("ok"));
    let run = rig.run(&steps);
    let first = begin(&run, "pay", Value::Null).unwrap();
    assert_eq!(
        first,
        crate::workflow::Started {
            run: RUN.to_string(),
            outcome: Outcome::Parked {
                wake: Some(NOW_MS + 1_500),
                signals: Vec::new(),
            },
        }
    );
    let timer = rig
        .journal
        .events(RUN)
        .into_iter()
        .find_map(|event| match event {
            Event::TimerScheduled { cause, at, .. } => Some((cause, at)),
            _ => None,
        });
    assert_eq!(timer, Some((Cause::Retry, NOW_MS + 1_500)));
    assert_eq!(run.resume(RUN).unwrap().unwrap(), first.outcome);
    let outcome = settle(&run, &rig.clock, first.outcome);
    assert_eq!(outcome, Outcome::Completed(text("ok")));
    let keys: Vec<String> = steps.calls().into_iter().map(|call| call.key).collect();
    assert_eq!(keys, [key(RUN, "charge", 1, 1), key(RUN, "charge", 1, 2)]);
}

#[test]
fn a_fatal_failure_is_not_retried_and_fails_the_run() {
    let def = workflow("pay")
        .step("charge")
        .policy(retrying(5, 0.0))
        .build();
    let rig = Rig::new(vec![def]);
    let steps = ScriptedSteps::new().fails("charge", Failure::fatal("card refused"));
    let outcome = begin(&rig.run(&steps), "pay", Value::Null).unwrap().outcome;
    assert!(failed(&outcome).message.contains("card refused"));
    assert_eq!(steps.calls().len(), 1);
}

#[test]
fn a_step_that_fails_for_good_hands_over_to_its_on_error_node() {
    let def = workflow("pay")
        .step("charge")
        .on_error("apologise")
        .step("apologise")
        .build();
    let rig = Rig::new(vec![def]);
    let steps = ScriptedSteps::new()
        .fails("charge", Failure::fatal("refused"))
        .returns("apologise", text("sorry"));
    let outcome = begin(&rig.run(&steps), "pay", Value::Null).unwrap().outcome;
    assert_eq!(outcome, Outcome::Completed(text("sorry")));
}

#[test]
fn parallel_steps_really_run_at_the_same_time_and_join() {
    let def = workflow("fan")
        .parallel("fan", &["x", "y"], Join::All)
        .next("done")
        .step("x")
        .step("y")
        .step("done")
        .build();
    let rig = Rig::new(vec![def]);
    let gate = Arc::new(Gate::new());
    let met = Arc::clone(&gate);
    let steps = Oracle::new(move |call| match call.node.as_str() {
        "x" | "y" if met.meet(2) => Ok(text("met")),
        "x" | "y" => Err(Failure::fatal("the other branch never ran beside this one")),
        _ => Ok(text("joined")),
    });
    let outcome = begin(&rig.run(&steps), "fan", Value::Null).unwrap().outcome;
    assert_eq!(outcome, Outcome::Completed(text("joined")));
    let mut ran = steps.ran();
    ran.sort();
    assert_eq!(ran, ["done", "x", "y"]);
}

#[test]
fn a_cycle_visits_its_step_again_until_the_branch_holds() {
    let enough = Condition::Compare {
        path: "steps.count".to_string(),
        op: Op::Ge,
        value: number(3.0),
    };
    let def = workflow("count")
        .step("count")
        .next("loop")
        .branch("loop", vec![(enough, "done")], Some("count"))
        .step("done")
        .build();
    let rig = Rig::new(vec![def]);
    let steps = Oracle::new(|call| Ok(number(f64::from(call.visit))));
    let outcome = begin(&rig.run(&steps), "count", Value::Null)
        .unwrap()
        .outcome;
    assert_eq!(outcome, Outcome::Completed(number(1.0)));
    let visits: Vec<u32> = steps.calls().iter().map(|call| call.visit).collect();
    assert_eq!(visits, [1, 2, 3, 1]);
}

#[test]
fn a_sleeping_run_parks_until_the_clock_reaches_its_wake() {
    let def = workflow("nap")
        .sleep("nap", 1_000)
        .next("after")
        .step("after")
        .build();
    let rig = Rig::new(vec![def]);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let parked = begin(&run, "nap", Value::Null).unwrap().outcome;
    let wake = NOW_MS + 1_000;
    assert_eq!(
        parked,
        Outcome::Parked {
            wake: Some(wake),
            signals: Vec::new(),
        }
    );
    rig.clock.set(wake - 1);
    assert_eq!(run.resume(RUN).unwrap().unwrap(), parked);
    assert!(steps.ran().is_empty());
    rig.clock.set(wake);
    assert_eq!(
        run.resume(RUN).unwrap().unwrap(),
        Outcome::Completed(text("after#1"))
    );
}

fn waiting(timeout: Option<u64>) -> sdk::workflow::Definition {
    workflow("wait")
        .sleep("nap", 1_000)
        .next("wait")
        .signal("wait", "approved", timeout)
        .next("after")
        .step("after")
        .build()
}

#[test]
fn a_signal_sent_after_the_wait_began_wakes_the_run() {
    let rig = Rig::new(vec![waiting(None)]);
    let steps = Oracle::new(|call| Ok(call.state.clone()));
    let run = rig.run(&steps);
    let parked = begin(&run, "wait", Value::Null).unwrap().outcome;
    rig.clock.set(NOW_MS + 1_000);
    let waiting = run.resume(RUN).unwrap().unwrap();
    assert_eq!(
        waiting,
        Outcome::Parked {
            wake: None,
            signals: vec!["approved".to_string()],
        }
    );
    assert_ne!(parked, waiting);
    let outcome = run.signal(RUN, "approved", text("yes")).unwrap().unwrap();
    let state = completed(&outcome);
    let payload = state
        .get("signals")
        .and_then(|signals| signals.get("approved"));
    assert_eq!(payload, Some(&text("yes")));
}

#[test]
fn a_signal_sent_before_the_wait_is_taken_at_once_when_the_run_gets_there() {
    let rig = Rig::new(vec![waiting(None)]);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    begin(&run, "wait", Value::Null).unwrap();
    let still = run
        .signal(RUN, "approved", Value::Bool(true))
        .unwrap()
        .unwrap();
    assert!(matches!(still, Outcome::Parked { wake: Some(_), .. }));
    rig.clock.set(NOW_MS + 1_000);
    assert_eq!(
        run.resume(RUN).unwrap().unwrap(),
        Outcome::Completed(text("after#1"))
    );
}

#[test]
fn a_signal_that_never_comes_times_out_and_the_run_goes_on_without_it() {
    let rig = Rig::new(vec![waiting(Some(500))]);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let parked = begin(&run, "wait", Value::Null).unwrap().outcome;
    let outcome = settle(&run, &rig.clock, parked);
    assert_eq!(outcome, Outcome::Completed(text("after#1")));
    assert!(rig.names(RUN).contains(&"TimerFired"));
    assert!(!rig.names(RUN).contains(&"SignalTaken"));
}

#[test]
fn a_signal_to_a_run_that_was_never_started_is_refused() {
    let rig = Rig::new(vec![waiting(None)]);
    let steps = Oracle::echo();
    let error = rig
        .run(&steps)
        .signal(RUN, "approved", Value::Null)
        .unwrap_err();
    assert!(error.contains("start it first"), "{error}");
    let error = rig.run(&steps).signal(RUN, " ", Value::Null).unwrap_err();
    assert!(error.contains("signal"), "{error}");
}

fn parent(child_sleeps: bool) -> Vec<sdk::workflow::Definition> {
    let child = if child_sleeps {
        workflow("child")
            .sleep("nap", 2_000)
            .next("c")
            .step("c")
            .build()
    } else {
        workflow("child").step("c").build()
    };
    let parent = workflow("parent")
        .step("a")
        .next("kid")
        .sub("kid", "child", 1)
        .next("b")
        .step("b")
        .build();
    vec![child, parent]
}

#[test]
fn a_child_run_keeps_its_own_journal_and_hands_its_output_back() {
    let rig = Rig::new(parent(false));
    let steps = Oracle::new(|call| {
        Ok(text(&format!(
            "{}<{}",
            call.node,
            call.input.as_str().unwrap_or("")
        )))
    });
    let outcome = begin(&rig.run(&steps), "parent", text("in"))
        .unwrap()
        .outcome;
    assert_eq!(outcome, Outcome::Completed(text("b<c<a<in")));
    assert_eq!(rig.journal.runs(), ["r1", "r1/kid.1"]);
    assert!(rig.names("r1").contains(&"ChildFinished"));
    assert_eq!(rig.names("r1/kid.1").last(), Some(&"WorkflowCompleted"));
}

#[test]
fn a_parked_child_parks_its_parent_until_the_child_wakes() {
    let rig = Rig::new(parent(true));
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let parked = begin(&run, "parent", Value::Null).unwrap().outcome;
    assert_eq!(
        parked,
        Outcome::Parked {
            wake: Some(NOW_MS + 2_000),
            signals: Vec::new(),
        }
    );
    let outcome = settle(&run, &rig.clock, parked);
    assert_eq!(outcome, Outcome::Completed(text("b#1")));
    assert_eq!(steps.ran(), ["a", "c", "b"]);
}

fn saga() -> sdk::workflow::Definition {
    workflow("saga")
        .step("book")
        .undo("unbook")
        .next("charge")
        .step("charge")
        .undo("refund")
        .next("ship")
        .step("ship")
        .step("unbook")
        .step("refund")
        .build()
}

#[test]
fn a_failed_run_compensates_its_completed_steps_in_reverse_order() {
    let rig = Rig::new(vec![saga()]);
    let steps = Oracle::new(|call| match call.node.as_str() {
        "ship" => Err(Failure::fatal("no truck")),
        _ => Ok(call.input.clone()),
    });
    let outcome = begin(&rig.run(&steps), "saga", text("order"))
        .unwrap()
        .outcome;
    assert_eq!(failed(&outcome).message, "step ship failed: no truck");
    assert_eq!(steps.ran(), ["book", "charge", "ship", "refund", "unbook"]);
    let undo = steps
        .calls()
        .into_iter()
        .find(|call| call.node == "refund")
        .unwrap();
    assert_eq!(undo.input, text("order"));
    assert!(rig.names(RUN).contains(&"CompensationCompleted"));
}

#[test]
fn a_cancelled_run_compensates_and_ends_cancelled_once() {
    let def = workflow("cancel")
        .step("book")
        .undo("unbook")
        .next("wait")
        .signal("wait", "go", None)
        .next("never")
        .step("never")
        .step("unbook")
        .build();
    let rig = Rig::new(vec![def]);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    begin(&run, "cancel", Value::Null).unwrap();
    let outcome = run.cancel(RUN, Some("asked".to_string())).unwrap();
    assert_eq!(outcome, Some(Outcome::Cancelled));
    assert_eq!(steps.ran(), ["book", "unbook"]);
    let entries = rig.journal.entries(RUN).len();
    assert_eq!(run.cancel(RUN, None).unwrap().unwrap(), Outcome::Cancelled);
    assert_eq!(
        run.signal(RUN, "go", Value::Null).unwrap().unwrap(),
        Outcome::Cancelled
    );
    assert_eq!(rig.journal.entries(RUN).len(), entries);
}

#[test]
fn a_start_repeated_with_the_same_input_resumes_and_another_input_is_refused() {
    let rig = Rig::new(vec![workflow("line").step("a").build()]);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let first = begin(&run, "line", number(1.0)).unwrap();
    let again = begin(&run, "line", number(1.0)).unwrap();
    assert_eq!(first, again);
    assert_eq!(steps.ran(), ["a"]);
    let error = begin(&run, "line", number(2.0)).unwrap_err();
    assert!(error.contains("already holds a run of line"), "{error}");
}

#[test]
fn a_run_of_a_version_that_is_not_registered_is_refused_with_what_to_register() {
    let rig = Rig::new(vec![workflow("line").step("a").build()]);
    rig.journal.seed(
        RUN,
        vec![Event::WorkflowStarted {
            name: "line".to_string(),
            version: 2,
            input: Value::Null,
            given: None,
        }],
    );
    let steps = Oracle::echo();
    let error = rig.run(&steps).resume(RUN).unwrap_err();
    assert!(error.contains("register line version 2"), "{error}");
    let start = Start {
        workflow: "line".to_string(),
        version: Some(3),
        run: Some("r2".to_string()),
        input: Value::Null,
    };
    let error = rig.run(&steps).start(start).unwrap_err();
    assert!(error.contains("register line version 3"), "{error}");
    let other = Start {
        workflow: "other".to_string(),
        version: None,
        run: Some("r3".to_string()),
        input: Value::Null,
    };
    let error = rig.run(&steps).start(other).unwrap_err();
    assert!(error.contains("no version of other"), "{error}");
}

struct Sleepy<'a> {
    clock: &'a testkit::workflow::TestClock,
    gate: Gate,
    cancelled: std::sync::Mutex<Vec<String>>,
}

impl Steps for Sleepy<'_> {
    fn run(&self, call: &sdk::workflow::StepCall) -> Result<Value, Failure> {
        if call.attempt > 1 {
            return Ok(text("quick"));
        }
        self.clock.advance(5_000);
        self.gate.meet(1_000);
        Ok(text("late"))
    }

    fn cancel(&self, call: &sdk::workflow::StepCall, _why: &Failure) {
        self.cancelled.lock().unwrap().push(call.key.clone());
        self.gate.open();
    }
}

#[test]
fn an_attempt_past_its_start_to_close_is_cancelled_and_recorded_as_a_timeout() {
    let mut policy = retrying(2, 0.0);
    policy.start_to_close = Some(1_000);
    let def = workflow("slow").step("work").policy(policy).build();
    let rig = Rig::new(vec![def]);
    let steps = Sleepy {
        clock: &rig.clock,
        gate: Gate::new(),
        cancelled: std::sync::Mutex::default(),
    };
    let run = rig.run(&steps);
    let parked = begin(&run, "slow", Value::Null).unwrap().outcome;
    let failure = rig
        .journal
        .events(RUN)
        .into_iter()
        .find_map(|event| match event {
            Event::StepFailed { failure, .. } => Some(failure),
            _ => None,
        });
    let failure = failure.unwrap();
    assert_eq!((failure.kind.as_str(), failure.fatal), ("timeout", false));
    assert_eq!(*steps.cancelled.lock().unwrap(), [key(RUN, "work", 1, 1)]);
    assert_eq!(
        settle(&run, &rig.clock, parked),
        Outcome::Completed(text("quick"))
    );
}

#[test]
fn a_breaker_opens_after_failures_in_a_row_and_lets_attempts_through_after_its_cooldown() {
    let mut policy = retrying(5, 0.0);
    policy.breaker = Some(Breaker {
        key: "bank".to_string(),
        failures: 2,
        cooldown: 5_000,
    });
    let def = workflow("pay").step("charge").policy(policy).build();
    let rig = Rig::new(vec![def]);
    let steps = ScriptedSteps::new().fails_then("charge", 2, Failure::new("down"), text("paid"));
    let run = rig.run(&steps);
    let parked = begin(&run, "pay", Value::Null).unwrap().outcome;
    let outcome = settle(&run, &rig.clock, parked);
    assert_eq!(outcome, Outcome::Completed(text("paid")));
    assert_eq!(steps.calls().len(), 3);
    let kinds: Vec<String> = rig
        .journal
        .events(RUN)
        .into_iter()
        .filter_map(|event| match event {
            Event::StepFailed { failure, .. } => Some(failure.kind),
            _ => None,
        })
        .collect();
    assert_eq!(kinds, ["error", "error", "breaker"]);
    assert_eq!(rig.breakers.tally("bank"), sdk::workflow::Tally::default());
}

#[test]
fn a_query_folds_the_journal_and_writes_nothing() {
    let rig = Rig::new(vec![waiting(None)]);
    let steps = Oracle::echo();
    let run: Run = rig.run(&steps);
    begin(&run, "wait", number(4.0)).unwrap();
    let before = rig.journal.appends().len();
    let status = run.query(RUN).unwrap();
    assert_eq!(rig.journal.appends().len(), before);
    assert_eq!(
        (status.workflow.as_str(), status.phase),
        ("wait", Phase::Parked)
    );
    assert_eq!(status.tokens[0].waiting, Waiting::Timer(NOW_MS + 1_000));
    assert!(run.query("nobody").unwrap_err().contains("start it first"));
}

#[test]
fn a_child_left_behind_in_a_dropped_branch_is_cancelled_and_compensates() {
    let child = workflow("child")
        .step("book")
        .undo("unbook")
        .next("wait")
        .signal("wait", "go", None)
        .step("unbook")
        .build();
    let race = workflow("race")
        .parallel("race", &["quick", "kid"], Join::Any)
        .step("quick")
        .sub("kid", "child", 1)
        .build();
    let rig = Rig::new(vec![child, race]);
    let steps = Oracle::echo();
    let run = rig.run(&steps);
    let outcome = begin(&run, "race", Value::Null).unwrap().outcome;
    assert!(matches!(outcome, Outcome::Completed(_)), "{outcome:?}");
    assert_eq!(rig.names("r1/kid.1").last(), Some(&"WorkflowCancelled"));
    assert!(steps.ran().contains(&"unbook".to_string()));
    let entries = rig.journal.entries("r1/kid.1").len();
    run.resume(RUN).unwrap().unwrap();
    assert_eq!(rig.journal.entries("r1/kid.1").len(), entries);
}

#[test]
fn runs_that_nest_without_end_stop_at_the_depth_bound_and_fail() {
    let deep = workflow("deep").sub("again", "deep", 1).build();
    let rig = Rig::new(vec![deep]);
    let steps = Oracle::echo();
    let outcome = begin(&rig.run(&steps), "deep", Value::Null)
        .unwrap()
        .outcome;
    assert!(
        failed(&outcome).message.contains("nest deeper than 32"),
        "{outcome:?}"
    );
    assert_eq!(rig.journal.runs().len(), 32);
}
