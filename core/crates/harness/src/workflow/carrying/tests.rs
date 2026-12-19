use super::{Carrying, Claim};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

#[test]
fn a_run_is_carried_by_one_call_at_a_time() {
    let carrying = Carrying::new();
    assert!(carrying.claim("a"));
    assert!(!carrying.claim("a"));
    assert!(carrying.claim("b"));
    assert!(carrying.release("a"));
    assert!(carrying.claim("a"));
}

#[test]
fn a_poke_keeps_the_carrier_going_once_more_and_a_cancel_poke_marks_the_run() {
    let carrying = Carrying::new();
    assert_eq!(carrying.claim_or_poke("a", false), Claim::Taken);
    assert!(!carrying.cancelled("a"));
    assert_eq!(carrying.claim_or_poke("a", true), Claim::Poked);
    assert!(carrying.cancelled("a"));
    assert!(!carrying.release("a"));
    assert!(carrying.release("a"));
    assert!(!carrying.cancelled("a"));
    assert_eq!(carrying.claim_or_poke("a", false), Claim::Taken);
}

#[test]
fn a_call_that_waits_for_a_run_takes_it_once_its_carrier_lets_go() {
    let carrying = Arc::new(Carrying::new());
    assert!(carrying.claim("child"));
    let taken = Arc::new(AtomicBool::new(false));
    let waiter = {
        let (carrying, taken) = (Arc::clone(&carrying), Arc::clone(&taken));
        thread::spawn(move || {
            carrying.claim_waiting("child");
            taken.store(true, Ordering::SeqCst);
        })
    };
    thread::sleep(Duration::from_millis(30));
    assert!(!taken.load(Ordering::SeqCst));
    carrying.free("child");
    waiter.join().unwrap();
    assert!(taken.load(Ordering::SeqCst));
    assert!(!carrying.claim("child"));
}
