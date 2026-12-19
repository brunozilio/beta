use super::Steering;

#[test]
fn a_stopped_thread_stays_stopped_until_it_ends() {
    let steering = Steering::default();
    assert!(!steering.stopped("scout-1"));
    steering.stop("scout-1");
    assert!(steering.stopped("scout-1") && !steering.stopped("scout-2"));
    steering.ended("scout-1");
    assert!(!steering.stopped("scout-1"));
}

#[test]
fn what_the_channel_tells_a_thread_is_heard_once_in_the_order_told() {
    let steering = Steering::default();
    steering.tell("scout-1", "look left");
    steering.tell("scout-1", "then right");
    assert_eq!(
        steering.heard("scout-1"),
        Some("look left\n\nthen right".to_string())
    );
    assert_eq!(steering.heard("scout-1"), None);
}
