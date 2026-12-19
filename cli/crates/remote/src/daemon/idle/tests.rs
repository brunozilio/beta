use super::{Cause, Quiet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn it_stops_only_after_the_whole_wait_with_nothing_to_run() {
    let busy = Arc::new(AtomicBool::new(true));
    let (stop, stopped) = channel();
    let working = Arc::clone(&busy);
    let quiet = Quiet::new();
    quiet.watch(
        Duration::from_millis(200),
        move || working.load(Ordering::SeqCst),
        stop,
    );
    assert!(stopped.recv_timeout(Duration::from_millis(500)).is_err());
    busy.store(false, Ordering::SeqCst);
    assert!(stopped.recv_timeout(Duration::from_millis(100)).is_err());
    assert_eq!(
        stopped.recv_timeout(Duration::from_secs(5)),
        Ok(Cause::Idle)
    );
}
