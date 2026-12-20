use crate::workflow::testing::{
    Driver, External, RUN, START, applied, echo, entry, finish, number, object, replays, retrying,
    script, text,
};
use crate::workflow::{Command, StepRun, UndoRun, check};
use json::Value;
use sdk::workflow::idempotency::key;
use sdk::workflow::{Cause, Condition, Event, Failure, Join, Kind, Op, Outcome};
use testkit::workflow::workflow;

fn at_least(path: &str, value: f64) -> Condition {
    Condition::Compare {
        path: path.to_string(),
        op: Op::Ge,
        value: number(value),
    }
}

#[test]
fn a_linear_workflow_runs_each_step_once_and_completes_with_the_last_output() {
    let def = workflow("line").chain(&["a", "b", "c"]).build();
    let (driver, outcome) = finish(&def, number(1.0), echo());
    assert_eq!(outcome, Outcome::Completed(text("c#1")));
    assert_eq!(driver.ran(), vec!["a", "b", "c"]);
    assert_eq!(driver.names().last(), Some(&"WorkflowCompleted"));
}

#[test]
fn a_linear_workflow_replays_to_the_same_history_after_a_crash_at_any_entry() {
    let def = workflow("line").chain(&["a", "b", "c"]).build();
    replays(&def, number(1.0), echo());
}

#[test]
fn each_step_takes_the_output_of_the_step_before_it_as_input() {
    let def = workflow("line").chain(&["a", "b"]).build();
    let (driver, _) = finish(&def, text("seed"), echo());
    let inputs: Vec<Value> = driver
        .events()
        .into_iter()
        .filter_map(|event| match event {
            Event::StepScheduled { input, .. } => Some(input),
            _ => None,
        })
        .collect();
    assert_eq!(inputs, vec![text("seed"), text("a#1")]);
}

#[test]
fn a_step_carries_the_idempotency_key_of_its_run_node_visit_and_attempt() {
    let def = workflow("line").step("a").build();
    let decision = Driver::new(&def, Value::Null, echo()).decide();
    let Some(Command::RunStep(step)) = decision.commands.first() else {
        panic!("the first step should run");
    };
    assert_eq!(step.key, key(RUN, "a", 1, 1));
    assert!(!step.scheduled);
    assert_eq!(decision.outcome, None);
}

#[test]
fn a_failing_step_is_retried_after_its_backoff_and_then_succeeds() {
    let def = workflow("retry").step("a").policy(retrying(3)).build();
    let flaky = script(|_, _, attempt, _| {
        if attempt < 3 {
            Err(Failure::new("busy"))
        } else {
            Ok(text("done"))
        }
    });
    let (driver, outcome) = finish(&def, Value::Null, flaky);
    assert_eq!(outcome, Outcome::Completed(text("done")));
    let timers: Vec<i64> = driver
        .events()
        .into_iter()
        .filter_map(|event| match event {
            Event::TimerScheduled {
                cause: Cause::Retry,
                at,
                ..
            } => Some(at),
            _ => None,
        })
        .collect();
    assert_eq!(timers, vec![START + 1_000, START + 1_000 + 2_000]);
    let attempts: Vec<u32> = driver.calls.iter().map(|call| call.2).collect();
    assert_eq!(attempts, vec![1, 2, 3]);
    replays(
        &def,
        Value::Null,
        script(|_, _, attempt, _| {
            if attempt < 3 {
                Err(Failure::new("busy"))
            } else {
                Ok(text("done"))
            }
        }),
    );
}

#[test]
fn a_fatal_failure_is_not_retried_and_fails_the_run() {
    let def = workflow("fatal").step("a").policy(retrying(5)).build();
    let (driver, outcome) = finish(
        &def,
        Value::Null,
        script(|_, _, _, _| Err(Failure::fatal("card stolen"))),
    );
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(failure.message, "step a failed: card stolen");
    assert!(failure.fatal);
    assert_eq!(driver.calls.len(), 1);
}

#[test]
fn a_step_that_runs_out_of_attempts_fails_the_run_with_its_last_failure() {
    let def = workflow("tired").step("a").policy(retrying(2)).build();
    let (driver, outcome) = finish(
        &def,
        Value::Null,
        script(|_, _, attempt, _| Err(Failure::new(format!("no {attempt}")))),
    );
    assert_eq!(driver.calls.len(), 2);
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(failure.message, "step a failed: no 2");
}

#[test]
fn a_step_that_fails_for_good_hands_its_failure_to_its_on_error_node() {
    let def = workflow("guarded")
        .step("a")
        .on_error("rescue")
        .next("b")
        .step("b")
        .step("rescue")
        .build();
    let oracle = script(|node, _, _, input| match node {
        "a" => Err(Failure::of_kind("http", "down")),
        _ => Ok(input.clone()),
    });
    let (driver, outcome) = finish(&def, Value::Null, oracle);
    assert_eq!(driver.ran(), vec!["a", "rescue"]);
    assert_eq!(
        outcome,
        Outcome::Completed(Failure::of_kind("http", "down").to_json())
    );
    assert!(driver.events().contains(&Event::Transitioned {
        from: "a".to_string(),
        to: "rescue".to_string(),
    }));
}

fn fan(join: Join) -> sdk::workflow::Definition {
    workflow("fan")
        .parallel("fan", &["x", "y"], join)
        .next("z")
        .step("x")
        .step("y")
        .step("z")
        .build()
}

#[test]
fn a_parallel_with_join_all_runs_every_branch_and_hands_their_outputs_to_the_next_node() {
    let def = fan(Join::All);
    let (driver, outcome) = finish(
        &def,
        Value::Null,
        script(|node, _, _, input| match node {
            "z" => Ok(input.clone()),
            _ => Ok(text(node)),
        }),
    );
    assert_eq!(
        outcome,
        Outcome::Completed(object(&[("x", text("x")), ("y", text("y"))]))
    );
    assert_eq!(driver.ran(), vec!["x", "y", "z"]);
    replays(&def, Value::Null, echo());
}

#[test]
fn a_parallel_with_join_any_drops_the_other_branches_and_their_timers() {
    let def = workflow("race")
        .parallel("race", &["quick", "slow"], Join::Any)
        .next("after")
        .step("quick")
        .sleep("slow", 60_000)
        .next("late")
        .step("late")
        .step("after")
        .build();
    let (driver, outcome) = finish(&def, Value::Null, echo());
    assert_eq!(outcome, Outcome::Completed(text("after#1")));
    assert_eq!(driver.ran(), vec!["quick", "after"]);
    assert_eq!(driver.now, START);
    replays(&def, Value::Null, echo());
}

#[test]
fn a_parallel_with_join_count_goes_on_once_enough_branches_joined() {
    let def = workflow("vote")
        .parallel("vote", &["a", "b", "c"], Join::Count(2))
        .next("tally")
        .step("a")
        .step("b")
        .sleep("c", 1_000)
        .step("tally")
        .build();
    let (driver, outcome) = finish(
        &def,
        Value::Null,
        script(|node, _, _, input| match node {
            "tally" => Ok(input.clone()),
            _ => Ok(text(node)),
        }),
    );
    assert_eq!(
        outcome,
        Outcome::Completed(object(&[("a", text("a")), ("b", text("b"))]))
    );
    let joined = driver
        .names()
        .iter()
        .filter(|name| **name == "BranchJoined")
        .count();
    assert_eq!(joined, 2);
}

fn counting(limit: u64) -> sdk::workflow::Definition {
    workflow("count")
        .max_transitions(limit)
        .step("count")
        .next("loop")
        .branch(
            "loop",
            vec![(at_least("steps.count", 3.0), "done")],
            Some("count"),
        )
        .step("done")
        .build()
}

fn visits() -> crate::workflow::testing::Script {
    script(|_, visit, _, _| Ok(number(f64::from(visit))))
}

#[test]
fn a_cycle_visits_its_nodes_again_until_the_branch_condition_holds() {
    let def = counting(1_000);
    check(&def).unwrap();
    let (driver, outcome) = finish(&def, Value::Null, visits());
    assert_eq!(outcome, Outcome::Completed(number(1.0)));
    let counted: Vec<u32> = driver
        .calls
        .iter()
        .filter(|call| call.0 == "count")
        .map(|call| call.1)
        .collect();
    assert_eq!(counted, vec![1, 2, 3]);
    replays(&def, Value::Null, visits());
}

#[test]
fn a_run_that_passes_max_transitions_fails() {
    let def = counting(3);
    let (_, outcome) = finish(&def, Value::Null, script(|_, _, _, _| Ok(number(0.0))));
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(failure.kind, "max_transitions");
}

#[test]
fn a_join_that_can_never_hold_fails_the_run_as_a_deadlock() {
    let def = workflow("stuck")
        .parallel("fan", &["x", "y"], Join::Count(3))
        .step("x")
        .step("y")
        .build();
    let (_, outcome) = finish(&def, Value::Null, echo());
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(failure.kind, "deadlock");
}

#[test]
fn a_sleep_parks_the_run_until_its_timer_is_due() {
    let def = workflow("nap")
        .step("a")
        .next("nap")
        .sleep("nap", 5_000)
        .next("b")
        .step("b")
        .build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    assert_eq!(driver.turn(), None);
    let parked = driver.turn();
    assert_eq!(
        parked,
        Some(Outcome::Parked {
            wake: Some(START + 5_000),
            signals: vec![]
        })
    );
    assert_eq!(driver.decide().record, vec![]);
    driver.now = START + 4_999;
    assert_eq!(driver.turn(), parked);
    driver.now = START + 5_000;
    assert_eq!(driver.run(), Outcome::Completed(text("b#1")));
    replays(&def, Value::Null, echo());
}

#[test]
fn an_until_in_the_past_fires_at_once() {
    let def = workflow("late")
        .until("when", sdk::workflow::At::Path("input.at".to_string()))
        .next("b")
        .step("b")
        .build();
    let (driver, outcome) = finish(&def, object(&[("at", number(5.0))]), echo());
    assert_eq!(outcome, Outcome::Completed(text("b#1")));
    assert_eq!(driver.now, START);
}

#[test]
fn an_until_that_reads_no_time_fails_the_run() {
    let def = workflow("late")
        .until("when", sdk::workflow::At::Path("input.at".to_string()))
        .build();
    let (_, outcome) = finish(&def, object(&[("at", text("soon"))]), echo());
    assert!(matches!(outcome, Outcome::Failed(failure) if failure.message.contains("until when")));
}

#[test]
fn a_signal_that_arrived_before_the_wait_is_taken_at_once() {
    let def = workflow("ok")
        .sleep("nap", 1_000)
        .next("wait")
        .signal("wait", "approve", None)
        .next("b")
        .step("b")
        .build();
    let signalled = echo().then(External::Signal("approve".to_string(), text("yes")));
    let (driver, outcome) = finish(&def, Value::Null, signalled.clone());
    assert_eq!(outcome, Outcome::Completed(text("b#1")));
    let last = driver.decisions.last().unwrap();
    assert_eq!(
        last.state.get("signals"),
        Some(&object(&[("approve", text("yes"))]))
    );
    replays(&def, Value::Null, signalled);
}

#[test]
fn a_signal_wait_parks_until_the_signal_comes() {
    let def = workflow("ok")
        .signal("wait", "approve", None)
        .next("b")
        .step("b")
        .build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    assert_eq!(
        driver.run(),
        Outcome::Parked {
            wake: None,
            signals: vec!["approve".to_string()]
        }
    );
    driver.outside(External::Signal("approve".to_string(), Value::Bool(true)));
    assert_eq!(driver.run(), Outcome::Completed(text("b#1")));
}

fn waits_then_checks() -> sdk::workflow::Definition {
    let exists = Condition::Exists {
        path: "signals.approve".to_string(),
    };
    workflow("ok")
        .signal("wait", "approve", Some(1_000))
        .next("check")
        .branch("check", vec![(exists, "yes")], Some("no"))
        .step("yes")
        .step("no")
        .build()
}

#[test]
fn a_signal_that_times_out_leaves_its_name_absent_from_the_state_for_a_branch_to_test() {
    let def = waits_then_checks();
    let (driver, outcome) = finish(&def, Value::Null, echo());
    assert_eq!(outcome, Outcome::Completed(text("no#1")));
    assert_eq!(driver.now, START + 1_000);
    let last = driver.decisions.last().unwrap();
    assert_eq!(last.state.get("signals"), Some(&object(&[])));
    replays(&def, Value::Null, echo());
}

#[test]
fn a_signal_with_a_null_payload_is_present_and_unlike_a_timeout() {
    let def = waits_then_checks();
    let signalled = echo().then(External::Signal("approve".to_string(), Value::Null));
    let (driver, outcome) = finish(&def, Value::Null, signalled.clone());
    assert_eq!(outcome, Outcome::Completed(text("yes#1")));
    let last = driver.decisions.last().unwrap();
    assert_eq!(
        last.state.get("signals"),
        Some(&object(&[("approve", Value::Null)]))
    );
    replays(&def, Value::Null, signalled);
}

#[test]
fn a_timeout_on_a_later_visit_removes_the_payload_an_earlier_visit_took() {
    let taken = Condition::Exists {
        path: "signals.approve".to_string(),
    };
    let def = workflow("again")
        .signal("wait", "approve", Some(1_000))
        .next("check")
        .branch("check", vec![(taken, "wait")], Some("end"))
        .step("end")
        .build();
    let signalled = echo().then(External::Signal("approve".to_string(), number(1.0)));
    let (driver, outcome) = finish(&def, Value::Null, signalled);
    assert_eq!(outcome, Outcome::Completed(text("end#1")));
    let visits = driver.calls.iter().filter(|call| call.0 == "end").count();
    assert_eq!(visits, 1);
    assert!(driver.names().contains(&"TimerFired"));
}

#[test]
fn a_signal_that_comes_before_its_timeout_wins() {
    let def = workflow("ok")
        .signal("wait", "approve", Some(1_000))
        .next("b")
        .step("b")
        .build();
    let signalled = echo().then(External::Signal("approve".to_string(), number(1.0)));
    let (driver, outcome) = finish(&def, Value::Null, signalled.clone());
    assert_eq!(outcome, Outcome::Completed(text("b#1")));
    assert!(!driver.names().contains(&"TimerFired"));
    replays(&def, Value::Null, signalled);
}

#[test]
fn signals_with_one_name_are_taken_in_the_order_they_arrived() {
    let def = workflow("twice")
        .signal("wait", "tick", None)
        .next("loop")
        .branch(
            "loop",
            vec![(at_least("signals.tick", 2.0), "end")],
            Some("wait"),
        )
        .step("end")
        .build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.outside(External::Signal("tick".to_string(), number(1.0)));
    driver.outside(External::Signal("tick".to_string(), number(2.0)));
    assert_eq!(driver.run(), Outcome::Completed(text("end#1")));
    let taken = driver
        .names()
        .iter()
        .filter(|name| **name == "SignalTaken")
        .count();
    assert_eq!(taken, 2);
}

#[test]
fn a_child_run_hands_its_output_to_the_parent() {
    let def = workflow("parent")
        .sub("kid", "child", 1)
        .next("b")
        .step("b")
        .build();
    let children = script(|_, _, _, input| Ok(input.clone())).children(|run| Some(Ok(text(run))));
    let (driver, outcome) = finish(&def, Value::Null, children.clone());
    assert_eq!(outcome, Outcome::Completed(text("run-1/kid.1")));
    assert!(driver.names().contains(&"ChildStarted"));
    replays(&def, Value::Null, children);
}

#[test]
fn a_parent_parks_while_its_child_runs_and_goes_on_when_it_finishes() {
    let def = workflow("parent").sub("kid", "child", 1).build();
    let mut driver = Driver::new(&def, number(4.0), echo());
    assert_eq!(
        driver.run(),
        Outcome::Parked {
            wake: None,
            signals: vec![]
        }
    );
    let awaited = driver.decide().commands;
    assert!(
        matches!(awaited.as_slice(), [Command::AwaitChild(child)] if child.run == "run-1/kid.1")
    );
    assert!(!awaited[0].advances());
    driver.push(Event::ChildFinished {
        node: "kid".to_string(),
        visit: 1,
        run: "run-1/kid.1".to_string(),
        result: Ok(number(8.0)),
    });
    assert_eq!(driver.run(), Outcome::Completed(number(8.0)));
}

#[test]
fn a_failed_child_fails_the_parent() {
    let def = workflow("parent").sub("kid", "child", 1).build();
    let failing = echo().children(|_| Some(Err(Failure::new("broke"))));
    let (_, outcome) = finish(&def, Value::Null, failing);
    assert!(
        matches!(outcome, Outcome::Failed(failure) if failure.message == "child run run-1/kid.1 of kid failed: broke")
    );
}

#[test]
fn a_failed_child_with_on_error_hands_its_failure_to_that_node() {
    let def = workflow("parent")
        .sub("kid", "child", 1)
        .on_error("rescue")
        .next("b")
        .step("b")
        .step("rescue")
        .build();
    check(&def).unwrap();
    let failing = script(|node, _, _, input| Ok(object(&[(node, input.clone())])))
        .children(|_| Some(Err(Failure::of_kind("declined", "broke"))));
    let (driver, outcome) = finish(&def, Value::Null, failing.clone());
    let Outcome::Completed(output) = outcome else {
        panic!("the parent should complete through rescue");
    };
    let handed = output.get("rescue").unwrap();
    assert_eq!(handed.get("message"), Some(&text("broke")));
    assert_eq!(handed.get("kind"), Some(&text("declined")));
    assert!(!driver.ran().contains(&"b".to_string()));
    replays(&def, Value::Null, failing);
}

#[test]
fn a_child_left_behind_in_a_dropped_branch_is_cancelled() {
    let def = workflow("race")
        .parallel("race", &["quick", "kid"], Join::Any)
        .step("quick")
        .sub("kid", "child", 1)
        .build();
    let (driver, outcome) = finish(&def, Value::Null, echo());
    assert!(matches!(outcome, Outcome::Completed(_)));
    assert!(driver.cancelled.contains(&"run-1/kid.1".to_string()));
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
fn a_failed_run_compensates_completed_steps_in_reverse_order() {
    let def = saga();
    check(&def).unwrap();
    let failing = || {
        script(|node, _, _, input| match node {
            "ship" => Err(Failure::fatal("no truck")),
            _ => Ok(input.clone()),
        })
    };
    let (driver, outcome) = finish(&def, text("order"), failing());
    assert_eq!(
        driver.ran(),
        vec!["book", "charge", "ship", "refund", "unbook"]
    );
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(failure.message, "step ship failed: no truck");
    replays(&def, text("order"), failing());
}

#[test]
fn an_undo_is_retried_by_its_own_policy_and_one_that_fails_for_good_is_reported() {
    let def = workflow("saga")
        .step("book")
        .undo("unbook")
        .next("charge")
        .step("charge")
        .undo("refund")
        .next("ship")
        .step("ship")
        .step("unbook")
        .step("refund")
        .policy(retrying(2))
        .build();
    let failing = || {
        script(|node, _, _, input| match node {
            "ship" => Err(Failure::fatal("no truck")),
            "refund" => Err(Failure::new("bank down")),
            _ => Ok(input.clone()),
        })
    };
    let (driver, outcome) = finish(&def, Value::Null, failing());
    assert_eq!(
        driver.ran(),
        vec!["book", "charge", "ship", "refund", "refund", "unbook"]
    );
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(
        failure.message,
        "step ship failed: no truck; compensation failed too: refund could not undo charge: bank down"
    );
    replays(&def, Value::Null, failing());
}

#[test]
fn a_cancelled_run_compensates_and_ends_cancelled() {
    let def = workflow("cancel")
        .step("book")
        .undo("unbook")
        .next("wait")
        .signal("wait", "go", None)
        .next("never")
        .step("never")
        .step("unbook")
        .build();
    let cancelling = echo().then(External::Cancel);
    let (driver, outcome) = finish(&def, Value::Null, cancelling.clone());
    assert_eq!(outcome, Outcome::Cancelled);
    assert_eq!(driver.ran(), vec!["book", "unbook"]);
    assert_eq!(driver.names().last(), Some(&"WorkflowCancelled"));
    replays(&def, Value::Null, cancelling);
}

#[test]
fn a_step_scheduled_before_a_crash_is_run_again_with_the_same_attempt_and_key() {
    let def = workflow("crash").step("a").build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    let Some(Command::RunStep(step)) = driver.decide().commands.first().cloned() else {
        panic!("the step should run");
    };
    driver.push(step.schedule(step.input.clone()));
    let again = driver.decide();
    assert_eq!(again.record, vec![]);
    let Some(Command::RunStep(rerun)) = again.commands.first() else {
        panic!("the step should run again");
    };
    assert_eq!((rerun.attempt, &rerun.key), (1, &step.key));
    assert!(rerun.scheduled);
}

#[test]
fn a_step_past_its_schedule_to_close_stops_retrying_and_fails_with_a_timeout() {
    let mut policy = retrying(10);
    policy.schedule_to_close = Some(2_500);
    let def = workflow("slow").step("a").policy(policy).build();
    let slow = || script(|_, _, _, _| Err(Failure::new("busy"))).cost(1_000);
    let (driver, outcome) = finish(&def, Value::Null, slow());
    let Outcome::Failed(failure) = outcome else {
        panic!("the run should fail");
    };
    assert_eq!(failure.kind, "timeout");
    assert!(driver.calls.len() < 10);
    replays(&def, Value::Null, slow());
}

#[test]
fn a_step_takes_the_tighter_of_its_two_timeouts() {
    let mut policy = retrying(1);
    policy.start_to_close = Some(5_000);
    policy.schedule_to_close = Some(2_000);
    let def = workflow("slow").step("a").policy(policy).build();
    let decision = Driver::new(&def, Value::Null, echo()).decide();
    let Some(Command::RunStep(step)) = decision.commands.first() else {
        panic!("the step should run");
    };
    assert_eq!(step.timeout, Some(2_000));
}

#[test]
fn a_start_to_close_timeout_recorded_by_the_harness_is_retried_like_any_failure() {
    let def = workflow("slow").step("a").policy(retrying(2)).build();
    let timing_out = || {
        script(|_, _, attempt, _| {
            if attempt == 1 {
                Err(Failure::of_kind("timeout", "a ran past start_to_close"))
            } else {
                Ok(text("ok"))
            }
        })
    };
    let (_, outcome) = finish(&def, Value::Null, timing_out());
    assert_eq!(outcome, Outcome::Completed(text("ok")));
}

#[test]
fn deciding_a_parked_run_again_records_nothing() {
    let def = workflow("ok").signal("wait", "go", Some(10_000)).build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    let again = driver.decide();
    assert_eq!(again.record, vec![]);
    assert_eq!(again.commands, vec![]);
    assert_eq!(
        again.outcome,
        Some(Outcome::Parked {
            wake: Some(START + 10_000),
            signals: vec!["go".to_string()]
        })
    );
}

#[test]
fn deciding_a_finished_run_answers_its_outcome_and_records_nothing() {
    let def = workflow("line").step("a").build();
    let (driver, outcome) = finish(&def, Value::Null, echo());
    let again = driver.decide();
    assert_eq!(again.outcome, Some(outcome));
    assert_eq!(again.record, vec![]);
}

#[test]
fn a_parallel_inside_a_cycle_starts_fresh_branches_on_each_visit() {
    let def = workflow("rounds")
        .parallel("fan", &["x", "y"], Join::All)
        .next("loop")
        .branch("loop", vec![(at_least("steps.x", 2.0), "end")], Some("fan"))
        .step("x")
        .step("y")
        .step("end")
        .build();
    check(&def).unwrap();
    let (driver, outcome) = finish(&def, Value::Null, visits());
    assert_eq!(outcome, Outcome::Completed(number(1.0)));
    assert_eq!(driver.ran(), vec!["x", "y", "x", "y", "end"]);
    replays(&def, Value::Null, visits());
}

#[test]
fn a_nested_parallel_joins_inside_its_branch_before_the_outer_join() {
    let def = workflow("nest")
        .parallel("outer", &["inner", "solo"], Join::All)
        .next("end")
        .parallel("inner", &["a", "b"], Join::All)
        .step("a")
        .step("b")
        .step("solo")
        .step("end")
        .build();
    check(&def).unwrap();
    let (driver, outcome) = finish(&def, Value::Null, echo());
    assert_eq!(outcome, Outcome::Completed(text("end#1")));
    assert_eq!(driver.ran(), vec!["solo", "a", "b", "end"]);
    replays(&def, Value::Null, echo());
}

#[test]
fn a_failure_in_one_branch_fails_the_run_and_compensates_every_branch() {
    let def = workflow("fan")
        .parallel("fan", &["x", "y"], Join::All)
        .step("x")
        .undo("ux")
        .step("y")
        .step("ux")
        .build();
    let failing = || {
        script(|node, _, _, _| match node {
            "y" => Err(Failure::fatal("no")),
            _ => Ok(Value::Null),
        })
    };
    let (driver, outcome) = finish(&def, Value::Null, failing());
    assert!(matches!(outcome, Outcome::Failed(_)));
    assert_eq!(driver.ran(), vec!["x", "y", "ux"]);
    replays(&def, Value::Null, failing());
}

#[test]
fn a_branch_that_completes_after_a_sibling_failed_for_good_is_compensated() {
    let def = workflow("fan")
        .parallel("fan", &["y", "x"], Join::All)
        .step("y")
        .step("x")
        .undo("ux")
        .step("ux")
        .build();
    let failing = || {
        script(|node, _, _, _| match node {
            "y" => Err(Failure::fatal("no")),
            _ => Ok(Value::Null),
        })
    };
    let (driver, outcome) = finish(&def, Value::Null, failing());
    assert!(matches!(outcome, Outcome::Failed(_)));
    assert_eq!(driver.ran(), vec!["y", "x", "ux"]);
    replays(&def, Value::Null, failing());
}

fn begin_step(driver: &mut Driver) -> StepRun {
    let decision = driver.decide();
    driver.append(decision.record.clone());
    let step = decision
        .commands
        .into_iter()
        .find_map(|command| match command {
            Command::RunStep(step) => Some(step),
            _ => None,
        });
    let step = step.expect("a step should be due");
    driver.push(step.schedule(step.input.clone()));
    step
}

fn begin_undo(driver: &mut Driver) -> UndoRun {
    let decision = driver.decide();
    driver.append(decision.record.clone());
    let undo = decision
        .commands
        .into_iter()
        .find_map(|command| match command {
            Command::Compensate(undo) => Some(undo),
            _ => None,
        });
    let undo = undo.expect("an undo should be due");
    driver.push(undo.schedule());
    undo
}

fn undoable_chain(steps: &[&str]) -> sdk::workflow::Definition {
    let mut builder = workflow("saga");
    for (index, step) in steps.iter().enumerate() {
        builder = builder.step(step).undo(&format!("u{step}"));
        if let Some(next) = steps.get(index + 1) {
            builder = builder.next(next);
        }
    }
    for step in steps {
        builder = builder.step(&format!("u{step}"));
    }
    builder.build()
}

#[test]
fn a_step_that_completes_after_a_cancel_before_compensation_starts_is_compensated() {
    let def = undoable_chain(&["a"]);
    let mut driver = Driver::new(&def, Value::Null, echo());
    let step = begin_step(&mut driver);
    driver.outside(External::Cancel);
    driver.push(step.finish(Ok(text("a#1"))));
    let undo = begin_undo(&mut driver);
    assert_eq!((undo.undo.as_str(), &undo.input), ("ua", &text("a#1")));
    assert_eq!(driver.run(), Outcome::Cancelled);
    assert_eq!(driver.ran(), vec!["ua"]);
    assert_eq!(driver.names().last(), Some(&"WorkflowCancelled"));
}

#[test]
fn a_step_that_completes_while_an_undo_runs_is_compensated_right_after_it() {
    let def = undoable_chain(&["a", "b"]);
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    let step = begin_step(&mut driver);
    driver.outside(External::Cancel);
    begin_undo(&mut driver);
    driver.push(step.finish(Ok(text("b#1"))));
    assert_eq!(driver.run(), Outcome::Cancelled);
    assert_eq!(driver.ran(), vec!["a", "ua", "ub"]);
}

#[test]
fn a_step_that_completes_between_two_undos_is_compensated_before_the_next() {
    let def = undoable_chain(&["a", "b", "c"]);
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    driver.turn();
    let step = begin_step(&mut driver);
    driver.outside(External::Cancel);
    let undo = begin_undo(&mut driver);
    assert_eq!(undo.undo, "ub");
    driver.push(undo.finish(Ok(Value::Null)));
    driver.push(step.finish(Ok(text("c#1"))));
    assert_eq!(driver.run(), Outcome::Cancelled);
    assert_eq!(driver.ran(), vec!["a", "b", "uc", "ua"]);
}

#[test]
fn a_cancel_after_the_end_changes_nothing() {
    let def = workflow("line").step("a").build();
    let (mut driver, outcome) = finish(&def, Value::Null, echo());
    driver.outside(External::Cancel);
    assert_eq!(driver.decide().outcome, Some(outcome));
}

#[test]
fn the_decision_hands_the_harness_the_state_to_give_each_step() {
    let def = workflow("line").chain(&["a", "b"]).build();
    let mut driver = Driver::new(&def, number(3.0), echo());
    driver.turn();
    let decision = driver.decide();
    assert_eq!(decision.state.get("input"), Some(&number(3.0)));
    assert_eq!(
        decision.state.get("steps"),
        Some(&object(&[("a", text("a#1"))]))
    );
}

#[test]
fn a_definition_built_with_the_kind_helper_runs_like_any_other() {
    let def = workflow("plain").node("only", Kind::step()).build();
    let (_, outcome) = finish(&def, Value::Null, echo());
    assert_eq!(outcome, Outcome::Completed(text("only#1")));
}

fn ladder(rungs: usize) -> sdk::workflow::Definition {
    let always = Condition::Exists {
        path: "input".to_string(),
    };
    let mut draft = workflow("ladder");
    for rung in 0..rungs {
        let next = if rung + 1 == rungs {
            "top".to_string()
        } else {
            format!("r{}", rung + 1)
        };
        draft = draft.branch(
            &format!("r{rung}"),
            vec![(always.clone(), next.as_str())],
            Some("top"),
        );
    }
    draft.step("top").build()
}

#[test]
fn each_recorded_transition_carries_the_change_since_the_one_before() {
    let def = workflow("line").chain(&["a", "b", "c"]).build();
    let (driver, _) = finish(&def, Value::Null, echo());
    let changes: Vec<_> = driver
        .decisions
        .iter()
        .flat_map(|d| d.changes.clone())
        .collect();
    assert_eq!(changes.len(), 2);
    assert_eq!(changes[0].diff.added, vec!["steps.a".to_string()]);
    assert_eq!(changes[0].before.get("steps"), Some(&object(&[])));
    assert_eq!(changes[1].diff.added, vec!["steps.b".to_string()]);
    assert_eq!(changes[1].before, changes[0].after);
    let moved = driver.decisions.iter().map(|d| {
        let named = d
            .record
            .iter()
            .filter(|event| matches!(event, Event::Transitioned { .. }));
        named.count()
    });
    let counts: Vec<usize> = driver.decisions.iter().map(|d| d.changes.len()).collect();
    assert_eq!(counts, moved.collect::<Vec<_>>());
}

#[test]
fn the_first_change_of_a_decision_starts_from_the_last_transition_in_the_history() {
    let def = workflow("line").chain(&["a", "b", "c"]).build();
    let (driver, _) = finish(&def, Value::Null, echo());
    let completed_b = driver
        .history
        .iter()
        .position(|e| matches!(&e.event, Event::StepCompleted { node, .. } if node == "b"))
        .unwrap();
    let resumed = Driver::resume(&def, driver.history[..=completed_b].to_vec(), echo());
    let decision = resumed.decide();
    assert_eq!(decision.changes.len(), 1);
    assert_eq!(decision.changes[0].diff.added, vec!["steps.b".to_string()]);
    let steps = decision.changes[0].before.get("steps").unwrap();
    assert!(steps.get("a").is_some() && steps.get("b").is_none());
}

#[test]
fn deciding_applies_each_entry_and_each_derived_event_once_whatever_the_transitions() {
    for rungs in [10, 200] {
        let def = ladder(rungs);
        check(&def).unwrap();
        let start = Event::WorkflowStarted {
            name: def.name.clone(),
            version: 1,
            input: Value::Null,
            given: None,
        };
        let history = vec![entry(1, START, start)];
        let before = applied();
        let decision = crate::workflow::decide(&def, RUN, &history, START).unwrap();
        assert_eq!(decision.changes.len(), rungs);
        assert_eq!(applied() - before, decision.record.len() as u64);
        let mut longer = history.clone();
        for (offset, event) in decision.record.iter().enumerate() {
            longer.push(entry(offset as u64 + 2, START, event.clone()));
        }
        let before = applied();
        let again = crate::workflow::decide(&def, RUN, &longer, START).unwrap();
        assert!(again.changes.is_empty());
        assert_eq!(applied() - before, (longer.len() - 1) as u64);
    }
}
