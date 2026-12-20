use super::*;

fn work() -> Work {
    Work {
        machine: Arc::new(Machine::new(Vec::new())),
        home: "/nowhere".to_string(),
        halted: Halted::default(),
        told: Told::default(),
        followed: Followed::default(),
        noted: Box::new(|_, _| {}),
    }
}

#[test]
fn a_background_command_is_listed_with_its_log_and_stops() {
    let work = work();
    let id = work
        .machine
        .shell
        .start("echo ready; sleep 30", "/")
        .unwrap();
    let mut log = String::new();
    for _ in 0..200 {
        log = work.log(&id);
        if log.contains("ready") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(log, "ready");
    assert!(work.jobs()[0].running);
    work.stop_job(&id).unwrap();
    let stopped = &work.jobs()[0];
    assert!(!stopped.running);
    assert_eq!(stopped.state, builtin::tools::state(Some(-1)));
}

#[test]
fn stopping_an_agent_marks_its_id_once() {
    let work = work();
    work.stop_agent("explore-1");
    work.stop_agent("explore-1");
    assert_eq!(*lock(&work.halted), ["explore-1"]);
}

#[test]
fn what_the_person_tells_an_agent_waits_for_it_in_order() {
    let work = work();
    work.tell_agent("explore-1", "first");
    work.tell_agent("explore-1", "second");
    assert_eq!(
        *lock(&work.told),
        [
            ("explore-1".to_string(), "first".to_string()),
            ("explore-1".to_string(), "second".to_string())
        ]
    );
}

#[test]
fn a_long_log_keeps_its_last_lines() {
    assert_eq!(tail("a\nb\nc", 2), "b\nc");
    assert_eq!(tail("a", 5), "a");
}
