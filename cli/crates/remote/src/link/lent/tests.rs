use super::{Answer, Asked};
use crate::link::{Link, Phone};
use crate::value::{text, whole};
use json::Value;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};

fn parsed(line: &str) -> Value {
    json::parse(line).unwrap()
}

#[test]
fn a_question_goes_to_one_terminal_and_can_be_taken_back() {
    let link = Link::default();
    let (outbox, inbox) = channel();
    link.state().outbox = Some(outbox);
    let asked = Asked {
        id: 3,
        method: "POST".into(),
        path: "/v1/chat/completions".into(),
        body: "{}".into(),
    };
    link.ask_to(7, &asked);
    link.unask_to(7, 3);
    let sent: Vec<Value> = inbox.try_iter().map(|line| parsed(&line)).collect();
    let body = |at: usize| sent[at].get("body").unwrap().clone();
    assert_eq!(whole(&sent[0], "to"), Some(7));
    assert_eq!(Asked::read(&body(0)), Some(asked));
    assert_eq!(text(&body(1), "type"), "unask");
    assert_eq!(whole(&body(1), "id"), Some(3));
}

#[test]
fn only_a_get_or_a_post_to_a_path_is_asked() {
    let read = |line: &str| Asked::read(&parsed(line));
    assert!(read(r#"{"id":1,"method":"GET","path":"/v1/models"}"#).is_some());
    assert!(read(r#"{"id":1,"method":"DELETE","path":"/v1/models"}"#).is_none());
    assert!(read(r#"{"id":1,"method":"GET","path":"http://elsewhere/"}"#).is_none());
    assert!(read(r#"{"method":"GET","path":"/v1/models"}"#).is_none());
}

#[test]
fn an_answer_needs_its_id_and_status_and_fits_a_bound() {
    let read = |line: &str| Answer::read(&parsed(line));
    let answer = read(r#"{"id":2,"status":200,"data":"data: x\n","done":true}"#).unwrap();
    assert_eq!((answer.id, answer.status, answer.done), (2, 200, true));
    assert!(read(r#"{"status":200,"data":""}"#).is_none());
    assert!(read(r#"{"id":2,"status":70000,"data":""}"#).is_none());
    let long = format!(
        r#"{{"id":2,"status":200,"data":"{}"}}"#,
        "x".repeat(1_000_001)
    );
    assert!(read(&long).is_none());
}

#[test]
fn an_answer_from_a_terminal_that_joined_is_heard_by_the_session() {
    let link = Link::default();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    link.watch(Arc::new(move |event| kept.lock().unwrap().push(event)));
    link.receive(
        r#"{"type":"in","phone":5,"body":{"type":"answer","id":1,"status":200,"data":"hi"}}"#,
    );
    link.receive(r#"{"type":"join","phone":5,"columns":60,"rows":20}"#);
    link.receive(
        r#"{"type":"in","phone":5,"body":{"type":"answer","id":1,"status":200,"data":"hi"}}"#,
    );
    let answered: Vec<Phone> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|event| matches!(event, Phone::Answered { .. }))
        .cloned()
        .collect();
    let answer = Answer {
        id: 1,
        status: 200,
        data: "hi".into(),
        done: false,
    };
    assert_eq!(answered, [Phone::Answered { phone: 5, answer }]);
}
