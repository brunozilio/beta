use super::*;
use sdk::front::Request;
use sdk::{Answer, Question};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, channel};

fn linked(headless: bool) -> (Link, Receiver<String>) {
    let link = Link::default();
    let (outbox, inbox) = channel();
    {
        let mut state = link.state();
        state.outbox = Some(outbox);
        state.headless = headless;
    }
    (link, inbox)
}

fn bodies(inbox: &Receiver<String>) -> Vec<Value> {
    let lines = inbox.try_iter().filter_map(|line| json::parse(&line).ok());
    lines.filter_map(|line| line.get("body").cloned()).collect()
}

fn request(args: &Value) -> Request<'_> {
    Request {
        tool: "bash",
        args,
        preview: None,
    }
}

#[test]
fn approvals_go_to_the_phone_only_when_one_can_answer() {
    let args = Value::Null;
    assert_eq!(Link::default().approve(&request(&args)), None);
    let (link, _inbox) = linked(false);
    assert_eq!(link.approve(&request(&args)), None);
    link.receive(r#"{"type":"join","phone":1}"#);
    assert_eq!(link.approve(&request(&args)), Some(1));
    let (headless, _inbox) = linked(true);
    assert_eq!(headless.approve(&request(&args)), Some(1));
}

#[test]
fn a_joining_phone_gets_the_history_and_the_open_approvals() {
    let (link, inbox) = linked(true);
    link.said("hi");
    link.show(&Show::Text("Hel"));
    link.show(&Show::Text("lo"));
    let args = Value::Null;
    link.approve(&request(&args));
    bodies(&inbox);
    link.receive(r#"{"type":"join","phone":7}"#);
    let hello = bodies(&inbox).pop().unwrap();
    assert_eq!(crate::value::kind(&hello), "hello");
    assert_eq!(
        hello.get("items").and_then(Value::as_array).unwrap().len(),
        2
    );
    assert_eq!(
        hello
            .get("pending")
            .and_then(Value::as_array)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn a_phone_answer_counts_only_for_an_open_request_and_settling_forgets_it() {
    let (link, _inbox) = linked(true);
    let args = Value::Null;
    let id = link.approve(&request(&args)).unwrap();
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"answer","id":99,"answer":"yes"}}"#);
    assert_eq!(link.answer(99), None);
    link.receive(&format!(
        r#"{{"type":"in","phone":1,"body":{{"type":"answer","id":{id},"answer":"always"}}}}"#
    ));
    assert_eq!(link.wait_answer(id), Answer::Always);
    link.settle(id);
    assert_eq!(link.answer(id), None);
}

#[test]
fn a_question_reply_carries_the_labels_or_nothing() {
    let (link, _inbox) = linked(true);
    let choices = vec![("A".to_string(), String::new())];
    let question = Question {
        text: "Pick",
        choices: &choices,
        multi: false,
    };
    let id = link.ask(&question).unwrap();
    link.receive(&format!(
        r#"{{"type":"in","phone":1,"body":{{"type":"reply","id":{id},"choices":["A"]}}}}"#
    ));
    assert_eq!(link.reply(id), Some(Some(vec!["A".to_string()])));
}

#[test]
fn phone_messages_queue_and_an_interrupt_is_cleared_by_the_next_turn() {
    let (link, _inbox) = linked(true);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"send","text":"  go  "}}"#);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"send","text":"   "}}"#);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"interrupt"}}"#);
    assert_eq!(link.take(), Some("go".to_string()));
    assert_eq!(link.take(), None);
    assert!(link.interrupted());
    link.busy(true);
    assert!(!link.interrupted());
}

#[test]
fn a_phone_stops_one_agent_by_its_id_until_the_session_releases_it() {
    let (link, _inbox) = linked(true);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"stop_agent","id":"explore-1"}}"#);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"stop_agent","id":"explore-1"}}"#);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"stop_agent","id":"../x y"}}"#);
    assert!(link.stopped("explore-1"));
    assert!(!link.stopped("explore-2") && !link.stopped("../x y"));
    assert!(!link.interrupted());
    assert!(link.release("explore-1"));
    assert!(!link.release("explore-1"));
    assert!(!link.stopped("explore-1"));
}

#[test]
fn ending_or_unlinking_releases_every_wait() {
    let (link, _inbox) = linked(true);
    link.receive(r#"{"type":"end"}"#);
    assert_eq!(link.wait_message(), None);
    let (other, _inbox) = linked(true);
    other.unlink();
    assert!(!other.linked());
    assert_eq!(other.wait_answer(1), Answer::No);
}

#[test]
fn the_command_menu_is_kept_for_a_joining_phone_and_sent_when_it_changes() {
    let (link, inbox) = linked(true);
    let commands = vec![("model".to_string(), "pick the model".to_string())];
    let arguments = vec![(
        "model".to_string(),
        vec![("opus".to_string(), String::new())],
    )];
    link.menu(&commands, &arguments);
    let sent = bodies(&inbox).pop().unwrap();
    assert_eq!(crate::value::kind(&sent), "menu");
    link.receive(r#"{"type":"join","phone":1}"#);
    let hello = bodies(&inbox).pop().unwrap();
    let menu = hello.get("menu").unwrap();
    let listed = menu.get("commands").and_then(Value::as_array).unwrap();
    assert_eq!(crate::value::text(&listed[0], "name"), "model");
    let options = menu.get("arguments").and_then(Value::as_array).unwrap();
    assert_eq!(crate::value::text(&options[0], "command"), "model");
}

fn lines(inbox: &Receiver<String>) -> Vec<Value> {
    inbox
        .try_iter()
        .filter_map(|line| json::parse(&line).ok())
        .collect()
}

fn phone_sends(link: &Link, text: &str) {
    link.receive(&format!(
        r#"{{"type":"in","phone":1,"body":{{"type":"send","text":"{text}"}}}}"#
    ));
}

#[test]
fn a_panel_reaches_the_phone_only_for_a_command_the_phone_sent() {
    let (link, inbox) = linked(true);
    assert_eq!(link.panel("Model", &[], &["opus"], Input::Choice), None);
    assert!(
        bodies(&inbox)
            .iter()
            .all(|body| crate::value::kind(body) != "panel")
    );
    phone_sends(&link, "/model");
    assert_eq!(link.take(), Some("/model".to_string()));
    assert!(link.commanding());
    let id = link
        .panel(
            "Model",
            &["pick one".to_string()],
            &["opus", "haiku"],
            Input::Choice,
        )
        .unwrap();
    let panel = bodies(&inbox).pop().unwrap();
    assert_eq!(crate::value::kind(&panel), "panel");
    assert_eq!(panel.get("input"), Some(&Value::Null));
    link.receive(&format!(
        r#"{{"type":"in","phone":1,"body":{{"type":"reply","id":{id},"choices":["haiku"]}}}}"#
    ));
    assert_eq!(link.wait_choice(id, &["opus", "haiku"]), Some(1));
    link.handled();
    assert!(!link.commanding());
}

#[test]
fn a_panel_with_nothing_to_answer_is_sent_once_without_waiting() {
    let (link, inbox) = linked(true);
    phone_sends(&link, "/status");
    link.take();
    assert_eq!(
        link.panel("Status", &["ok".to_string()], &[], Input::Choice),
        None
    );
    let panel = bodies(&inbox).pop().unwrap();
    assert_eq!(panel.get("id"), Some(&crate::value::number(0)));
    let id = link.panel("Rename", &[], &[], Input::Text).unwrap();
    link.receive(&format!(
        r#"{{"type":"in","phone":1,"body":{{"type":"reply","id":{id},"choices":["New title"]}}}}"#
    ));
    assert_eq!(link.wait_text(id), Some("New title".to_string()));
}

#[test]
fn the_phone_picks_a_permission_mode_the_session_follows() {
    let (link, inbox) = linked(true);
    let current = Arc::new(AtomicUsize::new(0));
    link.modes(
        vec!["default".to_string(), "plan".to_string()],
        Arc::clone(&current),
    );
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"mode","mode":"unknown"}}"#);
    assert_eq!(current.load(Ordering::SeqCst), 0);
    link.receive(r#"{"type":"in","phone":1,"body":{"type":"mode","mode":"plan"}}"#);
    assert_eq!(current.load(Ordering::SeqCst), 1);
    let status = bodies(&inbox).pop().unwrap();
    assert_eq!(crate::value::text(&status, "mode"), "plan");
}

#[test]
fn the_phone_sees_its_queued_messages_until_the_session_takes_them() {
    let (link, inbox) = linked(true);
    phone_sends(&link, "first");
    let queue = bodies(&inbox).pop().unwrap();
    assert_eq!(crate::value::kind(&queue), "queue");
    assert_eq!(
        queue.get("items").and_then(Value::as_array).unwrap().len(),
        1
    );
    link.take();
    let queue = bodies(&inbox).pop().unwrap();
    assert!(
        queue
            .get("items")
            .and_then(Value::as_array)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn the_session_state_says_working_waiting_or_idle() {
    let (link, inbox) = linked(true);
    let states = |inbox: &Receiver<String>| -> Vec<String> {
        lines(inbox)
            .iter()
            .filter(|line| crate::value::kind(line) == "meta")
            .map(|line| crate::value::text(line, "state").to_string())
            .collect()
    };
    link.busy(true);
    assert_eq!(states(&inbox).last().map(String::as_str), Some("working"));
    let args = Value::Null;
    let id = link.approve(&request(&args)).unwrap();
    assert_eq!(states(&inbox).last().map(String::as_str), Some("waiting"));
    link.settle(id);
    link.busy(false);
    assert_eq!(states(&inbox).last().map(String::as_str), Some("idle"));
}
