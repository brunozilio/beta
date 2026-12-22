use super::Sharing;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Barrier, PoisonError};
use std::thread;
use std::time::Duration;

#[test]
fn those_who_ask_while_one_reads_share_the_next_reading_and_never_an_older_one() {
    let (sharing, runs, disk) = (Sharing::default(), AtomicUsize::new(0), AtomicUsize::new(1));
    let begun = Barrier::new(2);
    let read = |slow: bool| {
        sharing.read("t", || {
            runs.fetch_add(1, Ordering::SeqCst);
            let seen = disk.load(Ordering::SeqCst).to_string();
            if slow {
                begun.wait();
                thread::sleep(Duration::from_millis(200));
            }
            seen
        })
    };
    thread::scope(|scope| {
        let first = scope.spawn(|| read(true));
        begun.wait();
        disk.store(2, Ordering::SeqCst);
        let others: Vec<_> = (0..6).map(|_| scope.spawn(|| read(false))).collect();
        assert_eq!(*first.join().unwrap(), "1");
        for other in others {
            assert_eq!(*other.join().unwrap(), "2");
        }
    });
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    let kept = sharing.0.lock().unwrap_or_else(PoisonError::into_inner);
    assert!(kept.is_empty());
}
