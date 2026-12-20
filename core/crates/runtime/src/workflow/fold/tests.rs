use crate::workflow::fold;
use crate::workflow::testing::{
    Driver, External, START, echo, entries, entry, finish, number, retrying, script, text,
};
use json::Value;
use sdk::workflow::{Definition, Event, Failure, Join, Outcome};
use testkit::workflow::workflow;

fn line() -> Definition {
    workflow("line").chain(&["a", "b"]).build()
}

fn started(def: &Definition) -> Event {
    Event::WorkflowStarted {
        name: def.name.clone(),
        version: def.version,
        input: Value::Null,
        given: None,
    }
}

fn scheduled(node: &str, visit: u32, attempt: u32) -> Event {
    Event::StepScheduled {
        node: node.to_string(),
        visit,
        attempt,
        key: "k".to_string(),
        input: Value::Null,
    }
}

fn completed(node: &str, visit: u32, attempt: u32) -> Event {
    Event::StepCompleted {
        node: node.to_string(),
        visit,
        attempt,
        output: Value::Null,
    }
}

fn refused(def: &Definition, events: Vec<Event>) -> String {
    match fold(def, &entries(events)) {
        Ok(state) => panic!("the history should be refused, got {state:?}"),
        Err(error) => error,
    }
}

#[test]
fn an_empty_history_is_refused_with_what_to_do() {
    let error = fold(&line(), &[]).unwrap_err();
    assert!(error.contains("start the run first"));
}

#[test]
fn a_history_that_does_not_begin_with_workflow_started_is_refused() {
    let error = refused(&line(), vec![scheduled("a", 1, 1)]);
    assert!(error.contains("begins with StepScheduled"));
}

#[test]
fn a_history_of_another_workflow_or_version_is_refused_with_the_one_to_use() {
    let other = workflow("line").version(2).chain(&["a", "b"]).build();
    let error = refused(&other, vec![started(&line())]);
    assert!(error.contains("decide it with that definition"));
    assert!(error.contains("line version 1"));
}

#[test]
fn a_history_numbered_out_of_order_is_refused() {
    let def = line();
    let history = vec![
        entry(1, START, started(&def)),
        entry(3, START, scheduled("a", 1, 1)),
    ];
    let error = fold(&def, &history).unwrap_err();
    assert!(error.contains("should be numbered 2"));
}

#[test]
fn a_result_for_an_attempt_never_scheduled_is_refused() {
    let def = line();
    let error = refused(&def, vec![started(&def), completed("a", 1, 1)]);
    assert!(error.contains("never scheduled"));
}

#[test]
fn a_result_given_twice_is_refused() {
    let def = line();
    let error = refused(
        &def,
        vec![
            started(&def),
            scheduled("a", 1, 1),
            completed("a", 1, 1),
            completed("a", 1, 1),
        ],
    );
    assert!(error.contains("already reported"));
}

#[test]
fn a_step_scheduled_where_no_token_stands_is_refused() {
    let def = line();
    let error = refused(&def, vec![started(&def), scheduled("b", 1, 1)]);
    assert!(error.contains("no token is at b"));
}

#[test]
fn a_step_scheduled_for_the_wrong_attempt_is_refused() {
    let def = line();
    let error = refused(&def, vec![started(&def), scheduled("a", 1, 2)]);
    assert!(error.contains("not ready to start"));
}

#[test]
fn a_node_the_definition_lacks_is_refused_as_another_version() {
    let def = line();
    let events = vec![
        started(&def),
        scheduled("a", 1, 1),
        completed("a", 1, 1),
        Event::Transitioned {
            from: "a".to_string(),
            to: "ghost".to_string(),
        },
    ];
    let error = refused(&def, events);
    assert!(error.contains("written by another definition"));
}

#[test]
fn a_move_the_definition_does_not_allow_is_refused() {
    let def = workflow("line").chain(&["a", "b", "c"]).build();
    let events = vec![
        started(&def),
        scheduled("a", 1, 1),
        completed("a", 1, 1),
        Event::Transitioned {
            from: "a".to_string(),
            to: "c".to_string(),
        },
    ];
    let error = refused(&def, events);
    assert!(error.contains("cannot move to c"));
}

#[test]
fn a_branch_recorded_against_its_conditions_is_refused() {
    let exists = sdk::workflow::Condition::Exists {
        path: "input.go".to_string(),
    };
    let def = workflow("pick")
        .branch("pick", vec![(exists, "yes")], Some("no"))
        .step("yes")
        .step("no")
        .build();
    let events = vec![
        started(&def),
        Event::Transitioned {
            from: "pick".to_string(),
            to: "yes".to_string(),
        },
    ];
    let error = refused(&def, events);
    assert!(error.contains("cannot move to yes"));
}

#[test]
fn a_timer_that_fires_without_being_scheduled_is_refused() {
    let def = workflow("nap").sleep("nap", 10).build();
    let error = refused(
        &def,
        vec![
            started(&def),
            Event::TimerFired {
                timer: "sleep:1:nap".to_string(),
            },
        ],
    );
    assert!(error.contains("not pending"));
}

#[test]
fn a_timer_that_does_not_fit_its_node_is_refused() {
    let def = workflow("nap").sleep("nap", 10).build();
    let timer = Event::TimerScheduled {
        timer: "retry:1:1:nap".to_string(),
        node: "nap".to_string(),
        visit: 1,
        cause: sdk::workflow::Cause::Retry,
        at: START,
    };
    let error = refused(&def, vec![started(&def), timer]);
    assert!(error.contains("does not fit"));
}

#[test]
fn a_signal_taken_that_never_came_is_refused() {
    let def = workflow("ok").signal("wait", "go", None).build();
    let taken = Event::SignalTaken {
        name: "go".to_string(),
        node: "wait".to_string(),
        visit: 1,
    };
    let error = refused(&def, vec![started(&def), taken]);
    assert!(error.contains("never came"));
}

#[test]
fn a_child_that_finishes_without_starting_is_refused() {
    let def = workflow("parent").sub("kid", "child", 1).build();
    let finished = Event::ChildFinished {
        node: "kid".to_string(),
        visit: 1,
        run: "r/kid.1".to_string(),
        result: Ok(Value::Null),
    };
    let error = refused(&def, vec![started(&def), finished]);
    assert!(error.contains("was not started"));
}

#[test]
fn a_child_of_another_workflow_is_refused() {
    let def = workflow("parent").sub("kid", "child", 1).build();
    let other = Event::ChildStarted {
        node: "kid".to_string(),
        visit: 1,
        run: "r/kid.1".to_string(),
        workflow: "stranger".to_string(),
        version: 1,
        input: Value::Null,
    };
    let error = refused(&def, vec![started(&def), other]);
    assert!(error.contains("not the child that node starts"));
}

#[test]
fn a_branch_started_out_of_order_is_refused() {
    let def = workflow("fan")
        .parallel("fan", &["x", "y"], Join::All)
        .step("x")
        .step("y")
        .build();
    let wrong = Event::BranchStarted {
        node: "fan".to_string(),
        visit: 1,
        branch: "y".to_string(),
    };
    let error = refused(&def, vec![started(&def), wrong]);
    assert!(error.contains("out of order"));
}

#[test]
fn a_branch_that_joins_before_its_end_is_refused() {
    let def = workflow("fan")
        .parallel("fan", &["x"], Join::All)
        .step("x")
        .build();
    let begun = Event::BranchStarted {
        node: "fan".to_string(),
        visit: 1,
        branch: "x".to_string(),
    };
    let joined = Event::BranchJoined {
        node: "fan".to_string(),
        visit: 1,
        branch: "x".to_string(),
    };
    let error = refused(&def, vec![started(&def), begun, joined]);
    assert!(error.contains("has not reached its end"));
}

#[test]
fn a_compensation_with_nothing_to_undo_is_refused() {
    let def = line();
    let undo = Event::CompensationScheduled {
        node: "a".to_string(),
        visit: 1,
        undo: "u".to_string(),
        attempt: 1,
        key: "k".to_string(),
    };
    let error = refused(&def, vec![started(&def), undo]);
    assert!(error.contains("not the compensation due next"));
}

#[test]
fn a_completion_before_the_end_is_refused() {
    let def = line();
    let error = refused(
        &def,
        vec![
            started(&def),
            Event::WorkflowCompleted {
                output: Value::Null,
            },
        ],
    );
    assert!(error.contains("before its token reached the end"));
}

#[test]
fn a_cancelled_end_without_a_cancel_request_is_refused() {
    let def = line();
    let error = refused(&def, vec![started(&def), Event::WorkflowCancelled]);
    assert!(error.contains("without a CancelRequested"));
}

#[test]
fn a_second_workflow_started_is_refused() {
    let def = line();
    let error = refused(&def, vec![started(&def), started(&def)]);
    assert!(error.contains("started twice"));
}

#[test]
fn events_after_the_end_are_refused_except_late_signals_and_cancels() {
    let def = workflow("one").step("a").build();
    let (driver, _) = finish(&def, Value::Null, echo());
    let mut events = driver.events();
    events.push(Event::SignalReceived {
        name: "late".to_string(),
        payload: Value::Null,
    });
    events.push(Event::CancelRequested { reason: None });
    let state = fold(&def, &entries(events.clone())).unwrap();
    assert!(matches!(state.finished, Some(Outcome::Completed(_))));
    events.push(scheduled("a", 1, 2));
    let error = refused(&def, events);
    assert!(error.contains("after the run ended"));
}

#[test]
fn a_late_result_of_a_dropped_branch_is_ignored() {
    let def = workflow("race")
        .parallel("race", &["quick", "slow"], Join::Any)
        .step("quick")
        .step("slow")
        .build();
    let events = vec![
        started(&def),
        Event::BranchStarted {
            node: "race".to_string(),
            visit: 1,
            branch: "quick".to_string(),
        },
        Event::BranchStarted {
            node: "race".to_string(),
            visit: 1,
            branch: "slow".to_string(),
        },
        scheduled("quick", 1, 1),
        scheduled("slow", 1, 1),
        completed("quick", 1, 1),
        Event::BranchJoined {
            node: "race".to_string(),
            visit: 1,
            branch: "quick".to_string(),
        },
        completed("slow", 1, 1),
    ];
    let state = fold(&def, &entries(events)).unwrap();
    assert_eq!(state.cursors.len(), 1);
    assert!(state.steps.iter().all(|(node, _)| node != "slow"));
}

#[test]
fn a_completion_folded_after_a_cancel_joins_the_steps_to_compensate_but_moves_nothing() {
    let def = workflow("one").step("a").undo("u").step("u").build();
    let events = vec![
        started(&def),
        scheduled("a", 1, 1),
        Event::CancelRequested { reason: None },
        completed("a", 1, 1),
    ];
    let state = fold(&def, &entries(events)).unwrap();
    let undone: Vec<(&str, &str)> = state
        .completed
        .iter()
        .map(|held| (held.node.as_str(), held.undo.as_str()))
        .collect();
    assert_eq!(undone, [("a", "u")]);
    assert!(state.steps.is_empty());
    assert!(state.frozen());
}

#[test]
fn no_mangled_history_makes_the_fold_or_the_decider_panic() {
    let def = workflow("saga")
        .step("book")
        .undo("unbook")
        .policy(retrying(2))
        .next("fan")
        .parallel("fan", &["x", "y"], Join::Any)
        .next("wait")
        .step("x")
        .sleep("y", 100)
        .signal("wait", "go", Some(50))
        .next("ship")
        .step("ship")
        .step("unbook")
        .build();
    let failing = script(|node, _, attempt, _| match (node, attempt) {
        ("book", 1) => Err(Failure::new("busy")),
        ("ship", _) => Err(Failure::fatal("no")),
        _ => Ok(number(1.0)),
    })
    .then(External::Signal("go".to_string(), text("now")));
    let (driver, _) = finish(&def, Value::Null, failing);
    let events = driver.events();
    for index in 0..events.len() {
        let mut dropped = events.clone();
        dropped.remove(index);
        let mut doubled = events.clone();
        doubled.insert(index, events[index].clone());
        let mut swapped = events.clone();
        if index + 1 < events.len() {
            swapped.swap(index, index + 1);
        }
        for mangled in [dropped, doubled, swapped] {
            let history = entries(mangled);
            let _ = fold(&def, &history);
            let _ = crate::workflow::decide(&def, "r", &history, START + 1_000_000);
        }
    }
}

#[test]
fn the_fold_of_every_prefix_of_a_finished_run_succeeds() {
    let def = workflow("line").chain(&["a", "b"]).build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.run();
    for cut in 1..=driver.history.len() {
        fold(&def, &driver.history[..cut]).unwrap();
    }
}
