use super::index;
use crate::print::testing::{kind, talking};
use commands::{Console, Seen};
use json::Value;

#[test]
fn a_choice_is_asked_as_a_dialog_and_answered_by_its_id() {
    let (printer, sink, _) = talking(&[r#"{"type":"console","id":1,"value":1}"#]);
    let picked = printer.choose("Pick one", &["Body"], &["Yes", "No"]);
    assert_eq!(picked, Ok(Some(1)));
    let events = sink.events();
    assert_eq!(
        events[0].to_json(),
        r#"{"type":"dialog","id":1,"kind":"choose","title":"Pick one","body":["Body"],"choices":["Yes","No"]}"#
    );
    assert_eq!(events.len(), 1);
}

#[test]
fn a_closed_dialog_answers_nothing_and_is_not_told_back() {
    let (printer, sink, _) = talking(&[r#"{"type":"console","id":1,"closed":true}"#]);
    assert_eq!(printer.pick("Pick", &["A", "B"]), Ok(None));
    assert_eq!(sink.events().len(), 1);
}

#[test]
fn an_interrupt_or_the_end_of_input_closes_the_dialog_and_says_so() {
    let (printer, sink, _) = talking(&[r#"{"type":"interrupt"}"#]);
    assert_eq!(printer.pick("Pick", &["A"]), Ok(None));
    let (ended, said, inbox) = talking(&[]);
    inbox.close();
    assert_eq!(ended.text("Name"), Ok(None));
    for events in [sink.events(), said.events()] {
        assert_eq!(events[1].to_json(), r#"{"type":"dialog_closed","id":1}"#);
    }
}

#[test]
fn an_index_out_of_the_choices_or_not_whole_counts_as_no_answer() {
    assert_eq!(index(&Value::Number(2.0), 3), Some(2));
    assert_eq!(index(&Value::Number(3.0), 3), None);
    assert_eq!(index(&Value::Number(-1.0), 3), None);
    assert_eq!(index(&Value::Number(1.5), 3), None);
    assert_eq!(index(&Value::String("1".to_string()), 3), None);
    let (printer, _, _) = talking(&[r#"{"type":"console","id":1,"value":7}"#]);
    assert_eq!(printer.pick("Pick", &["A"]), Ok(None));
}

#[test]
fn a_watched_dialog_ends_when_its_condition_changes() {
    let (printer, sink, _) = talking(&[]);
    let mut polls = 0;
    let mut changed = || {
        polls += 1;
        polls == 2
    };
    let seen = printer.watch("Browser", &["Waiting"], &["Back"], &mut changed);
    assert_eq!(seen, Ok(Seen::Changed));
    let events = sink.events();
    assert_eq!(kind(&events[0]), "dialog");
    assert_eq!(
        events[1].to_json(),
        r#"{"type":"dialog_closed","id":1,"changed":true}"#
    );
}

#[test]
fn a_watched_dialog_takes_a_pick_or_a_close_while_it_waits() {
    let (printer, sink, _) = talking(&[
        r#"{"type":"console","id":1,"value":0}"#,
        r#"{"type":"console","id":2,"closed":true}"#,
    ]);
    let mut never = || false;
    assert_eq!(
        printer.watch("Install?", &["ty"], &["Yes", "No"], &mut never),
        Ok(Seen::Picked(0))
    );
    assert_eq!(
        printer.code("r://code", &["Back"], &mut never),
        Ok(Seen::Closed)
    );
    let events = sink.events();
    assert_eq!(field(&events[0], "kind"), "watch");
    assert_eq!(field(&events[1], "kind"), "code");
    assert_eq!(field(&events[1], "code"), "r://code");
    assert_eq!(events.len(), 2);
}

fn field<'a>(event: &'a Value, key: &str) -> &'a str {
    event.get(key).and_then(Value::as_str).unwrap_or("")
}

#[test]
fn an_offer_nobody_asked_for_is_not_made_to_a_front_written_apart() {
    let (printer, sink, _) = talking(&[]);
    let mut never = || false;
    assert_eq!(
        printer.offer("Install?", &["ty"], &["Yes", "No"], &mut never),
        Ok(Seen::Closed)
    );
    assert!(sink.events().is_empty());
}
