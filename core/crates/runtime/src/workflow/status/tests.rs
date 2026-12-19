use crate::workflow::status;
use crate::workflow::testing::{Driver, External, RUN, START, echo, finish, retrying, script};
use json::Value;
use sdk::workflow::{Failure, Join, Outcome, Phase, Waiting};
use testkit::workflow::workflow;

#[test]
fn a_finished_run_reports_its_phase_and_no_tokens() {
    let def = workflow("line").chain(&["a", "b"]).build();
    let (driver, _) = finish(&def, Value::Null, echo());
    let status = status(&def, &driver.history, RUN).unwrap();
    assert_eq!(status.phase, Phase::Completed);
    assert!(status.tokens.is_empty());
    assert_eq!(status.transitions, 1);
    assert_eq!(
        (
            status.run.as_str(),
            status.workflow.as_str(),
            status.version
        ),
        (RUN, "line", 1)
    );
}

#[test]
fn a_run_waiting_for_a_signal_is_parked_with_the_signal_named() {
    let def = workflow("ok").signal("wait", "go", Some(1_000)).build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    let status = status(&def, &driver.history, RUN).unwrap();
    assert_eq!(status.phase, Phase::Parked);
    assert_eq!(status.tokens[0].waiting, Waiting::Signal("go".to_string()));
}

#[test]
fn a_run_in_backoff_shows_the_retry_time_and_the_failed_attempt() {
    let def = workflow("retry").step("a").policy(retrying(3)).build();
    let mut driver = Driver::new(
        &def,
        Value::Null,
        script(|_, _, _, _| Err(Failure::new("busy"))),
    );
    driver.turn();
    driver.turn();
    let status = status(&def, &driver.history, RUN).unwrap();
    assert_eq!(status.tokens[0].waiting, Waiting::Timer(START + 1_000));
    assert_eq!(status.tokens[0].attempt, 1);
    assert_eq!(status.phase, Phase::Parked);
}

#[test]
fn a_run_with_a_step_to_start_is_running() {
    let def = workflow("line").step("a").build();
    let driver = Driver::new(&def, Value::Null, echo());
    let status = status(&def, &driver.history, RUN).unwrap();
    assert_eq!(status.phase, Phase::Running);
    assert_eq!(
        (status.tokens[0].waiting.clone(), status.tokens[0].attempt),
        (Waiting::Ready, 1)
    );
}

#[test]
fn a_parallel_shows_its_join_and_each_branch_token() {
    let def = workflow("fan")
        .parallel("fan", &["x", "y"], Join::All)
        .sleep("x", 10)
        .signal("y", "go", None)
        .build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    let status = status(&def, &driver.history, RUN).unwrap();
    let waiting: Vec<Waiting> = status
        .tokens
        .iter()
        .map(|token| token.waiting.clone())
        .collect();
    assert_eq!(
        waiting,
        vec![
            Waiting::Join,
            Waiting::Timer(START + 10),
            Waiting::Signal("go".to_string())
        ]
    );
}

#[test]
fn a_run_with_an_open_child_waits_for_it() {
    let def = workflow("parent").sub("kid", "child", 1).build();
    let mut driver = Driver::new(&def, Value::Null, echo());
    driver.turn();
    let status = status(&def, &driver.history, RUN).unwrap();
    assert_eq!(
        status.tokens[0].waiting,
        Waiting::Child("run-1/kid.1".to_string())
    );
}

#[test]
fn a_cancelled_run_that_is_still_compensating_says_so() {
    let def = workflow("c")
        .step("a")
        .undo("u")
        .next("wait")
        .signal("wait", "go", None)
        .step("u")
        .build();
    let mut driver = Driver::new(&def, Value::Null, echo().then(External::Cancel));
    driver.run();
    let cut = driver
        .history
        .iter()
        .position(|entry| entry.event.name() == "CompensationScheduled")
        .unwrap();
    let status = status(&def, &driver.history[..=cut], RUN).unwrap();
    assert_eq!(status.phase, Phase::Compensating);
    let ended = super::status(&def, &driver.history, RUN).unwrap();
    assert_eq!(ended.phase, Phase::Cancelled);
}

#[test]
fn a_failed_run_reports_failed() {
    let def = workflow("f").step("a").build();
    let (driver, outcome) = finish(
        &def,
        Value::Null,
        script(|_, _, _, _| Err(Failure::new("no"))),
    );
    assert!(matches!(outcome, Outcome::Failed(_)));
    assert_eq!(
        status(&def, &driver.history, RUN).unwrap().phase,
        Phase::Failed
    );
}

#[test]
fn a_corrupt_history_is_an_error_for_a_query_too() {
    let def = workflow("f").step("a").build();
    assert!(status(&def, &[], RUN).is_err());
}
