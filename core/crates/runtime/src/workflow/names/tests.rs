use super::{
    child_run, overdue, overrun, retry_timer, settle, sleep_timer, timeout_timer, undo_key,
    undo_timer,
};
use crate::workflow::testing::retrying;
use sdk::workflow::{Failure, Policy};

#[test]
fn timer_ids_put_the_node_last_so_any_id_stays_unambiguous() {
    assert_eq!(retry_timer("a:1", 2, 3), "retry:2:3:a:1");
    assert_eq!(undo_timer("a", 1, 1), "undo:1:1:a");
    assert_eq!(sleep_timer("nap", 4), "sleep:4:nap");
    assert_eq!(timeout_timer("wait", 1), "timeout:1:wait");
    assert_ne!(retry_timer("a", 1, 1), undo_timer("a", 1, 1));
}

#[test]
fn a_child_run_id_joins_the_parent_run_the_node_and_the_visit() {
    assert_eq!(child_run("r", "kid", 3), "r/kid.3");
}

#[test]
fn an_undo_key_differs_from_the_key_of_the_step_it_undoes() {
    let step = sdk::workflow::idempotency::key("r", "a", 1, 1);
    assert_ne!(undo_key("r", "a", "u", 1, 1), step);
    assert_eq!(undo_key("r", "a", "u", 1, 1), undo_key("r", "a", "u", 1, 1));
}

#[test]
fn a_failure_is_retried_while_attempts_remain_and_it_is_not_fatal() {
    let policy = retrying(3);
    assert_eq!(settle(&policy, &Failure::new("no"), 2, None, 0), None);
    assert!(settle(&policy, &Failure::new("no"), 3, None, 0).is_some());
    assert!(settle(&policy, &Failure::fatal("no"), 1, None, 0).is_some());
}

#[test]
fn a_failure_past_schedule_to_close_is_final_and_says_why() {
    let policy = Policy {
        schedule_to_close: Some(100),
        ..retrying(5)
    };
    assert!(!overdue(&policy, Some(0), 99));
    assert!(overdue(&policy, Some(0), 100));
    let last = settle(&policy, &Failure::new("busy"), 1, Some(0), 100).unwrap();
    assert_eq!(last.kind, "timeout");
    assert!(last.message.contains("schedule_to_close of 100 ms"));
    assert!(overrun(&policy, None).message.ends_with("nothing"));
}
