use super::*;
use testkit::{Rig, args};

const INPUT: &str = r#"{"todos":[{"content":"read","status":"completed","activeForm":"Doing read"},{"content":"edit","status":"in_progress","activeForm":"Doing edit"},{"content":"test","status":"pending","activeForm":"Doing test"}]}"#;

#[test]
fn shows_the_tasks_and_returns_them_as_text() {
    let rig = Rig::new();
    let out = TodoWrite.run(&rig.ctx(), &args(INPUT)).unwrap();
    assert_eq!(out, "[x] read\n[~] edit\n[ ] test");
    let shown = rig.front.tasks.lock().unwrap();
    assert_eq!(
        shown[0],
        vec![
            ("read".to_string(), Task::Finished),
            ("edit".to_string(), Task::Running),
            ("test".to_string(), Task::Pending),
        ]
    );
}

#[test]
fn an_unknown_status_lists_the_valid_ones() {
    let rig = Rig::new();
    let err = TodoWrite
        .run(
            &rig.ctx(),
            &args(r#"{"todos":[{"content":"a","status":"done","activeForm":"Doing a"}]}"#),
        )
        .unwrap_err();
    assert!(err.contains("pending, in_progress or completed"));
    assert!(rig.front.tasks.lock().unwrap().is_empty());
}

#[test]
fn missing_todos_say_what_to_pass() {
    let rig = Rig::new();
    let err = TodoWrite.run(&rig.ctx(), &args("{}")).unwrap_err();
    assert!(err.contains("todos is missing"));
}

#[test]
fn an_empty_list_clears_the_tasks() {
    let rig = Rig::new();
    let out = TodoWrite.run(&rig.ctx(), &args(r#"{"todos":[]}"#)).unwrap();
    assert_eq!(out, "Task list is empty");
}

#[test]
fn is_read_only() {
    assert!(TodoWrite.read_only());
}
