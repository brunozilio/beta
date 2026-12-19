use crate::workflow::commands::timeout;
use crate::workflow::testing::number;
use crate::workflow::{Backoff, ChildRun, Command, StepRun, UndoRun};
use json::Value;
use sdk::workflow::{Cause, Event, Failure, Policy, Retry};

fn step() -> StepRun {
    StepRun {
        node: "a".to_string(),
        visit: 2,
        attempt: 3,
        key: "k".to_string(),
        input: Value::Null,
        timeout: None,
        scheduled: false,
    }
}

#[test]
fn a_step_run_schedules_with_the_input_the_hooks_left_and_finishes_with_its_result() {
    let run = step();
    let Event::StepScheduled {
        input,
        attempt,
        key,
        ..
    } = run.schedule(number(1.0))
    else {
        panic!("a step should be scheduled");
    };
    assert_eq!((input, attempt, key.as_str()), (number(1.0), 3, "k"));
    assert!(matches!(
        run.finish(Ok(Value::Null)),
        Event::StepCompleted { visit: 2, .. }
    ));
    assert!(matches!(
        run.finish(Err(Failure::new("no"))),
        Event::StepFailed { attempt: 3, .. }
    ));
}

#[test]
fn a_backoff_draws_its_delay_from_the_policy_and_schedules_a_retry_timer() {
    let backoff = Backoff {
        timer: "retry:1:2:a".to_string(),
        node: "a".to_string(),
        visit: 1,
        failed: 2,
        retry: Retry {
            jitter: 0.5,
            ..Retry::default()
        },
    };
    assert_eq!(backoff.delay(0.5), 2_000);
    assert_eq!(backoff.delay(0.0), 1_000);
    let Event::TimerScheduled { cause, at, .. } = backoff.schedule(1.0, 10) else {
        panic!("a timer should be scheduled");
    };
    assert_eq!((cause, at), (Cause::Retry, 10 + 3_000));
}

#[test]
fn a_child_run_starts_and_finishes_with_its_own_events() {
    let child = ChildRun {
        node: "kid".to_string(),
        visit: 1,
        run: "r/kid.1".to_string(),
        workflow: "child".to_string(),
        version: 1,
        input: Value::Null,
    };
    assert!(matches!(
        child.start(),
        Event::ChildStarted { version: 1, .. }
    ));
    assert!(matches!(
        child.finish(Err(Failure::new("no"))),
        Event::ChildFinished { result: Err(_), .. }
    ));
}

#[test]
fn an_undo_run_schedules_and_reports_its_compensation() {
    let undo = UndoRun {
        node: "a".to_string(),
        visit: 1,
        undo: "u".to_string(),
        attempt: 1,
        key: "k".to_string(),
        input: Value::Null,
        timeout: None,
        scheduled: true,
    };
    assert!(matches!(
        undo.schedule(),
        Event::CompensationScheduled { .. }
    ));
    assert!(matches!(
        undo.finish(Ok(Value::Null)),
        Event::CompensationCompleted { .. }
    ));
    assert!(matches!(
        undo.finish(Err(Failure::new("no"))),
        Event::CompensationFailed { .. }
    ));
    assert!(Command::Compensate(undo).reruns());
}

#[test]
fn only_commands_that_append_to_the_run_advance_it() {
    assert!(Command::RunStep(step()).advances());
    assert!(!Command::RunStep(step()).reruns());
    assert!(
        !Command::CancelChild {
            run: "r".to_string()
        }
        .advances()
    );
}

#[test]
fn the_timeout_of_an_attempt_is_the_tighter_of_both_limits_and_never_negative() {
    let policy = Policy {
        start_to_close: Some(500),
        schedule_to_close: Some(2_000),
        ..Policy::default()
    };
    assert_eq!(timeout(&policy, None, 0), Some(500));
    assert_eq!(timeout(&policy, Some(0), 1_800), Some(200));
    assert_eq!(timeout(&policy, Some(0), 5_000), Some(0));
    assert_eq!(timeout(&Policy::default(), Some(0), 5), None);
}
