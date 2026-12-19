use super::apply;
use crate::workflow::fold;
use crate::workflow::state::Stage;
use crate::workflow::testing::{START, entries, number};
use json::Value;
use sdk::workflow::{Event, Failure};
use testkit::workflow::workflow;

fn begun(def: &sdk::workflow::Definition) -> crate::workflow::State {
    let started = Event::WorkflowStarted {
        name: def.name.clone(),
        version: 1,
        input: Value::Null,
        given: None,
    };
    fold(def, &entries(vec![started])).unwrap()
}

#[test]
fn a_scheduled_step_runs_and_its_completion_records_its_output_and_undo() {
    let def = workflow("w").step("a").undo("u").step("u").build();
    let mut state = begun(&def);
    let scheduled = Event::StepScheduled {
        node: "a".to_string(),
        visit: 1,
        attempt: 1,
        key: "k".to_string(),
        input: Value::Null,
    };
    apply(&def, &mut state, &scheduled, START).unwrap();
    assert!(matches!(
        state.cursors[0].stage,
        Stage::Running { attempt: 1, .. }
    ));
    assert_eq!(state.cursors[0].first_scheduled, Some(START));
    let completed = Event::StepCompleted {
        node: "a".to_string(),
        visit: 1,
        attempt: 1,
        output: number(5.0),
    };
    apply(&def, &mut state, &completed, START).unwrap();
    assert_eq!(state.cursors[0].stage, Stage::Done);
    assert_eq!(state.completed.len(), 1);
    assert_eq!(state.completed[0].undo, "u");
}

#[test]
fn a_retriable_failure_waits_in_backoff_for_its_timer() {
    let def = workflow("w")
        .step("a")
        .policy(crate::workflow::testing::retrying(2))
        .build();
    let mut state = begun(&def);
    let scheduled = Event::StepScheduled {
        node: "a".to_string(),
        visit: 1,
        attempt: 1,
        key: "k".to_string(),
        input: Value::Null,
    };
    apply(&def, &mut state, &scheduled, START).unwrap();
    let failed = Event::StepFailed {
        node: "a".to_string(),
        visit: 1,
        attempt: 1,
        failure: Failure::new("busy"),
    };
    apply(&def, &mut state, &failed, START).unwrap();
    assert_eq!(
        state.cursors[0].stage,
        Stage::Backoff {
            failed: 1,
            timer: None
        }
    );
    assert_eq!(state.cursors[0].failure, Some(Failure::new("busy")));
}

#[test]
fn a_signal_received_at_any_time_is_buffered_in_arrival_order() {
    let def = workflow("w").step("a").build();
    let mut state = begun(&def);
    for (index, at) in [(1.0, 10), (2.0, 20)] {
        let received = Event::SignalReceived {
            name: "go".to_string(),
            payload: number(index),
        };
        apply(&def, &mut state, &received, at).unwrap();
    }
    let payloads: Vec<Value> = state
        .received
        .iter()
        .map(|held| held.payload.clone())
        .collect();
    assert_eq!(payloads, vec![number(1.0), number(2.0)]);
    assert_eq!(state.received[1].at, 20);
}
