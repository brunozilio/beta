use super::Steering;

#[test]
fn a_running_agent_hears_what_was_said_once_and_one_that_ended_leaves_it_to_be_said_again() {
    let steering = Steering::default();
    assert!(!steering.tell("explore-1", "hi"));
    steering.begun("explore-1");
    assert!(steering.tell("explore-1", "look here"));
    assert!(steering.tell("explore-1", "and there"));
    let heard = steering.heard("explore-1").unwrap();
    assert!(heard.ends_with("look here\n\nand there"));
    assert_eq!(steering.heard("explore-1"), None);
    assert!(steering.tell("explore-1", "late"));
    assert_eq!(steering.ended("explore-1"), ["late"]);
    assert!(!steering.tell("explore-1", "later"));
}

#[test]
fn only_a_running_agent_is_stopped_and_it_may_run_again() {
    let steering = Steering::default();
    steering.stop("explore-1");
    assert!(!steering.stopped("explore-1"));
    steering.begun("explore-1");
    steering.tell("explore-1", "go on");
    steering.stop("explore-1");
    assert!(steering.stopped("explore-1"));
    assert!(steering.ended("explore-1").is_empty());
    steering.begun("explore-1");
    assert!(!steering.stopped("explore-1"));
}
