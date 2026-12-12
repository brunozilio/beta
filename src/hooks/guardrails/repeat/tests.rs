use super::{Cycle, Loop, Retry};
use crate::hooks::guardrails::testing::{attempt, past};
use sdk::Guardrail;

const ARGS: &str = r#"{"path":"a.rs"}"#;

#[test]
fn the_same_call_in_a_row_is_stopped_at_the_limit() {
    let guard = Loop { limit: 3 };
    let next = attempt("read", ARGS, &[]);
    let twice = [past("read", ARGS, true), past("read", ARGS, true)];
    assert!(guard.check(&next.get(), &twice).is_ok());
    let thrice = [twice[0].clone(), twice[0].clone(), twice[0].clone()];
    assert!(guard.check(&next.get(), &thrice).is_err());
}

#[test]
fn a_different_call_in_between_resets_the_count() {
    let guard = Loop { limit: 2 };
    let next = attempt("read", ARGS, &[]);
    let mixed = [
        past("read", ARGS, true),
        past("Grep", "{}", true),
        past("read", ARGS, true),
    ];
    assert!(guard.check(&next.get(), &mixed).is_ok());
    assert!(
        guard
            .check(&attempt("read", "{}", &[]).get(), &mixed)
            .is_ok()
    );
}

#[test]
fn a_call_that_just_failed_cannot_be_repeated_unchanged() {
    let next = attempt("Bash", ARGS, &[]);
    assert!(
        Retry
            .check(&next.get(), &[past("Bash", ARGS, false)])
            .is_err()
    );
    assert!(
        Retry
            .check(&next.get(), &[past("Bash", ARGS, true)])
            .is_ok()
    );
    let fixed_between = [past("Bash", ARGS, false), past("edit", "{}", true)];
    assert!(Retry.check(&next.get(), &fixed_between).is_ok());
    assert!(Retry.check(&next.get(), &[]).is_ok());
}

#[test]
fn two_calls_alternating_twice_cannot_start_a_third_round() {
    let cycle = [
        past("read", ARGS, true),
        past("Grep", "{}", true),
        past("read", ARGS, true),
        past("Grep", "{}", true),
    ];
    let again = attempt("read", ARGS, &[]);
    assert!(Cycle.check(&again.get(), &cycle).is_err());
    assert!(Cycle.check(&again.get(), &cycle[..3]).is_ok());
    let other = attempt("read", r#"{"path":"b.rs"}"#, &[]);
    assert!(Cycle.check(&other.get(), &cycle).is_ok());
}

#[test]
fn a_different_call_inside_the_cycle_breaks_it() {
    let next = attempt("read", ARGS, &[]);
    let broken = [
        past("read", ARGS, true),
        past("Grep", "{}", true),
        past("read", ARGS, true),
        past("list", "{}", true),
    ];
    assert!(Cycle.check(&next.get(), &broken).is_ok());
    let same_call = [
        past("read", ARGS, true),
        past("read", ARGS, true),
        past("read", ARGS, true),
        past("read", ARGS, true),
    ];
    assert!(Cycle.check(&next.get(), &same_call).is_ok());
}

#[test]
fn a_refused_cycle_stays_refused_until_another_call_is_made() {
    let next = attempt("Grep", "{}", &[]);
    let refused = [
        past("Grep", "{}", true),
        past("read", ARGS, true),
        past("Grep", "{}", true),
        past("read", ARGS, false),
    ];
    assert!(Cycle.check(&next.get(), &refused).is_err());
}
