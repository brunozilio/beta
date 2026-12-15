use super::Remote;
use crate::link::Link;
use crate::steering::Steering;
use sdk::Front;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};

#[test]
fn a_turn_that_starts_as_the_session_closes_is_cancelled_though_it_reset_the_cancel_flag() {
    let front = Remote {
        link: Link::new(Weak::new()),
        cancelled: Arc::new(AtomicBool::new(false)),
        closing: Arc::new(AtomicBool::new(false)),
        attended: false,
        window: AtomicU64::new(0),
        steering: Arc::new(Steering::default()),
    };
    assert!(front.begin().is_ok() && !front.cancelled());
    front.closing.store(true, Ordering::SeqCst);
    assert!(front.begin().is_err());
    assert!(front.cancelled());
}
