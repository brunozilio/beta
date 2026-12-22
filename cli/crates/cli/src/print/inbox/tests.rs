use super::{Inbox, Message};
use std::io::Cursor;
use std::time::Duration;

fn fed(lines: &[&str]) -> Inbox {
    Inbox::reading(Cursor::new(lines.join("\n")))
}

#[test]
fn messages_come_in_order_and_the_end_of_input_ends_the_talk() {
    let inbox = fed(&[
        r#"{"type":"message","text":"First"}"#,
        "not json",
        r#"{"type":"message","text":"Then plan","mode":"plan"}"#,
        r#"{"type":"message","text":"   "}"#,
    ]);
    assert_eq!(
        inbox.next(),
        Some(Message {
            text: "First".to_string(),
            mode: None,
            by: None,
            pictures: Vec::new(),
            to: None,
        })
    );
    assert_eq!(
        inbox.next().map(|message| message.mode),
        Some(Some("plan".to_string()))
    );
    assert_eq!(inbox.next(), None);
}

#[test]
fn a_mode_line_moves_the_session_at_once_and_the_messages_that_wait_with_it() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"mode","mode":"bypass"}"#);
    let mode = Arc::new(AtomicUsize::new(0));
    inbox.follow(Arc::clone(&mode));
    assert_eq!(mode.load(Ordering::SeqCst), 3);
    inbox.take(r#"{"type":"message","text":"Go on","mode":"bypass"}"#);
    inbox.take(r#"{"type":"mode","mode":"careful"}"#);
    assert_eq!(mode.load(Ordering::SeqCst), 3);
    inbox.take(r#"{"type":"mode","mode":"default"}"#);
    assert_eq!(mode.load(Ordering::SeqCst), 0);
    let waited = inbox.next().and_then(|message| message.mode);
    assert_eq!(waited.as_deref(), Some("default"));
}

#[test]
fn a_reply_is_taken_by_its_id_whatever_came_first() {
    let inbox = fed(&[
        r#"{"type":"answer","id":2,"answers":[["B"]]}"#,
        r#"{"type":"permission","id":1,"allow":true}"#,
    ]);
    let first = inbox.reply(1).unwrap();
    assert_eq!(first.get("allow"), Some(&json::Value::Bool(true)));
    assert!(inbox.reply(2).is_some());
    assert_eq!(inbox.reply(3), None);
}

#[test]
fn an_interrupt_ends_the_wait_and_the_next_message_clears_it() {
    let inbox = Inbox::default();
    inbox.take(r#"{"type":"interrupt"}"#);
    assert!(inbox.interrupted());
    assert_eq!(inbox.reply(7), None);
    inbox.take(r#"{"type":"message","text":"Go on"}"#);
    assert!(inbox.next().is_some());
    assert!(!inbox.interrupted());
}

#[test]
fn a_reply_waits_for_the_line_that_carries_it() {
    let inbox = Inbox::default();
    let later = inbox.clone();
    let waiting = std::thread::spawn(move || later.reply(4));
    std::thread::sleep(std::time::Duration::from_millis(30));
    inbox.take(r#"{"type":"review","id":4,"verdict":"manual"}"#);
    assert!(waiting.join().unwrap().is_some());
}

#[test]
fn a_console_reply_is_waited_for_a_while_and_an_interrupt_ends_the_wait() {
    use super::Waited;
    let inbox = Inbox::default();
    let short = Duration::from_millis(5);
    assert_eq!(inbox.waited(1, short), Waited::Pending);
    inbox.take(r#"{"type":"console","id":1,"value":0}"#);
    let Waited::Reply(reply) = inbox.waited(1, short) else {
        panic!("the reply was not taken");
    };
    assert_eq!(reply.get("value"), Some(&json::Value::Number(0.0)));
    inbox.take(r#"{"type":"interrupt"}"#);
    assert_eq!(inbox.waited(2, short), Waited::Ended);
}

#[test]
fn a_message_carries_whoever_was_acting_when_it_was_read() {
    let home = std::env::temp_dir().join("inbox-acting");
    let home = home.to_string_lossy();
    let inbox = Inbox::default();
    inbox.trailed(crate::trail::Trail::printed(&home, "/w", None));
    let by = |role: &str| {
        format!(r#"{{"type":"by","id":"{role}","name":"{role}","role":"{role}","via":"web"}}"#)
    };
    inbox.take(&by("approver"));
    inbox.take(r#"{"type":"message","text":"!id"}"#);
    inbox.take(&by("operator"));
    inbox.take(r#"{"type":"message","text":"!ls"}"#);
    let role =
        |message: Option<Message>| message.and_then(|message| message.by).map(|by| by.who.role);
    assert_eq!(role(inbox.next()), Some(access::Role::Approver));
    assert_eq!(role(inbox.next()), Some(access::Role::Operator));
}

#[test]
fn a_message_may_be_only_the_images_it_brings() {
    let inbox = fed(&[
        r#"{"type":"message","text":"","images":[{"type":"image/png","data":"b25l"},{"type":"image/png"}]}"#,
    ]);
    let message = inbox.next().unwrap();
    assert_eq!(message.pictures.len(), 1);
    assert_eq!(message.pictures[0].bytes, b"one");
}

#[test]
fn the_talk_ends_only_when_what_was_written_to_an_agent_was_dealt_with() {
    let inbox = Inbox::default();
    inbox.watched();
    inbox.take(r#"{"type":"tell","thread":"explore-1","text":"and the tests?"}"#);
    inbox.close();
    let (told, ended) = std::sync::mpsc::channel();
    let talk = inbox.clone();
    std::thread::spawn(move || {
        while let Some(message) = talk.next() {
            told.send(Some(message)).unwrap();
        }
        told.send(None).unwrap();
    });
    let short = Duration::from_millis(100);
    assert!(
        ended.recv_timeout(short).is_err(),
        "it left the line unread"
    );
    let said = inbox.beside(short).unwrap();
    assert!(
        ended.recv_timeout(short).is_err(),
        "it left the line half done"
    );
    let word = |name: &str| said.get(name).and_then(json::Value::as_str).unwrap();
    inbox.carry(word("thread"), word("text"));
    inbox.dealt();
    let long = Duration::from_secs(5);
    let message = ended.recv_timeout(long).unwrap().unwrap();
    assert_eq!(message.to.as_deref(), Some("explore-1"));
    assert_eq!(ended.recv_timeout(long), Ok(None));
}
