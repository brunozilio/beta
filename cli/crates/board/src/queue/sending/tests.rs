use super::Sending;
use std::sync::mpsc::channel;
use std::time::Duration;

const SOON: Duration = Duration::from_secs(10);

#[test]
fn a_send_waits_only_for_another_of_the_same_task_and_leaves_nothing_behind() {
    let sending = &Sending::default();
    let (entered, enters) = channel();
    std::thread::scope(|scope| {
        sending.alone("a", || {
            for id in ["a", "b"] {
                let entered = entered.clone();
                scope.spawn(move || sending.alone(id, || entered.send(id).unwrap()));
            }
            assert_eq!(enters.recv_timeout(SOON), Ok("b"));
            assert!(enters.recv_timeout(Duration::from_millis(50)).is_err());
        });
        assert_eq!(enters.recv_timeout(SOON), Ok("a"));
    });
    sending.alone("c", || ());
    assert_eq!(sending.0.lock().unwrap().len(), 1);
}
