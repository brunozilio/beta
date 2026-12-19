use crate::hub::tests::{info, sent};
use crate::hub::{DISCONNECTED, Hub};
use crate::value::{object, string, text, whole};
use std::sync::mpsc::channel;
use std::time::Duration;

#[test]
fn a_call_gets_the_answer_with_its_id_and_fails_when_the_browser_leaves() {
    let hub = Hub::default();
    let (outbox, inbox) = channel();
    let connection = hub.link(info("a"), outbox);
    let answering = hub.clone();
    let worker = std::thread::spawn(move || {
        let first = sent(&inbox);
        let id = whole(&first, "id").unwrap();
        answering.answer("b", id, Ok(string("intruder")));
        answering.answer("a", id, Ok(string(text(&first, "tool"))));
        let second = sent(&inbox);
        assert!(whole(&second, "id").is_some());
        answering.unlink(connection);
    });
    let call = || object(vec![("type", string("call")), ("tool", string("find"))]);
    let wait = Duration::from_secs(5);
    assert_eq!(hub.call("a", call(), wait), Ok(string("find")));
    assert_eq!(hub.call("a", call(), wait), Err(DISCONNECTED.to_string()));
    worker.join().unwrap();
}
