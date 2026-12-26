use super::{AFTER, given_up, goes_on, marked, parked, tried};
use crate::card::{Card, LEFT, item, spoken};
use crate::queue::HELD;
use crate::resuming::CARRY_ON;
use crate::value::{figure, list, object, string, text};
use json::Value;

fn tool(status: &str) -> Value {
    item("tool", vec![("status", string(status))])
}

fn cut(items: Vec<Value>) -> Card {
    let mut card = Card::blank("a", vec![("session", string("s"))]);
    card.say("column", "working");
    card.say("state", "failed");
    card.items_with(|all| all.extend(items));
    card.push(spoken("error", LEFT));
    card
}

fn again(card: &mut Card, items: Vec<Value>) {
    marked(card);
    card.say("state", "failed");
    card.items_with(|all| all.extend(items));
    card.push(spoken("error", LEFT));
}

#[test]
fn a_turn_the_stop_cut_goes_on_and_one_that_failed_or_was_answered_does_not() {
    assert!(goes_on(&cut(vec![
        spoken("user", "fix it"),
        tool("failed")
    ])));
    assert!(goes_on(&cut(Vec::new())));
    let mut answered = cut(Vec::new());
    answered.push(spoken("user", "leave it"));
    assert!(!goes_on(&answered));
    let mut failed = cut(Vec::new());
    failed.push(spoken("error", "the provider refused"));
    assert!(!goes_on(&failed));
    let mut idle = cut(Vec::new());
    idle.say("state", "idle");
    assert!(!goes_on(&idle));
}

#[test]
fn what_the_person_stopped_moved_or_finished_stays_where_it_is() {
    let mut stopped = cut(Vec::new());
    stopped.set(HELD, Value::Bool(true));
    let mut planned = cut(Vec::new());
    planned.say("planState", "pending");
    let mut done = cut(Vec::new());
    done.say("column", "done");
    let mut aside = cut(Vec::new());
    aside.say("column", "backlog");
    let mut moved = cut(Vec::new());
    let stay = vec![
        ("column", string("review")),
        ("at", figure(u64::MAX / 4096)),
    ];
    moved.set("stays", Value::Array(vec![object(stay)]));
    for card in [stopped, planned, done, aside, moved] {
        assert!(!goes_on(&card), "{}", card.0.to_json());
    }
}

#[test]
fn a_turn_that_only_ran_a_command_does_not_go_on_and_a_permission_or_a_question_is_asked_again() {
    let ask = |status: &str| {
        let fields = vec![("ask", string("permission")), ("status", string(status))];
        item("ask", fields)
    };
    assert!(goes_on(&cut(vec![spoken("user", "x"), ask("expired")])));
    assert!(!goes_on(&cut(vec![spoken("user", "x"), ask("closed")])));
    let question = |more: Vec<(&str, Value)>| {
        let mut fields = vec![("ask", string("question")), ("status", string("expired"))];
        fields.extend(more);
        item("ask", fields)
    };
    let asked = vec![spoken("user", "x"), question(Vec::new())];
    assert!(goes_on(&cut(asked.clone())));
    assert!(goes_on(&cut([asked, vec![ask("expired")]].concat())));
    let drawn = question(vec![("drawing", string("d"))]);
    assert!(!goes_on(&cut(vec![spoken("user", "x"), drawn])));
    assert!(goes_on(&cut(vec![spoken("user", "x"), ask("answered")])));
    assert!(goes_on(&cut(vec![ask("expired"), spoken("user", "x")])));
    assert!(!goes_on(&cut(vec![spoken("user", "/usage")])));
    assert!(goes_on(&cut(vec![
        spoken("user", "/fix it"),
        tool("failed")
    ])));
}

#[test]
fn the_tries_in_a_row_are_counted_until_a_turn_ends_or_the_person_writes() {
    let mut card = cut(vec![tool("done")]);
    assert_eq!(tried(card.items()), 0);
    for count in 1..=3 {
        again(&mut card, vec![tool("failed")]);
        assert_eq!(tried(card.items()), count);
        assert!(goes_on(&card));
    }
    for kind in ["user", "result"] {
        let mut card = card.clone();
        card.push(spoken(kind, "done"));
        assert_eq!(tried(card.items()), 0, "{kind}");
    }
    given_up(&mut card);
    let last = text(card.items().last().unwrap(), "text");
    assert!(last.contains("3 tries") && last.contains("send a message"));
    assert!(!goes_on(&card));
}

#[test]
fn the_error_gives_way_to_one_quiet_note() {
    let mut card = cut(vec![tool("done")]);
    marked(&mut card);
    let note = card.items().last().unwrap();
    assert_eq!(text(note, "text"), "The server restarted");
    assert_eq!(list(&card.0, "items").len(), 2);
}

#[test]
fn a_task_an_older_version_left_waiting_its_turn_goes_on_unless_the_person_stopped_it() {
    let mut card = cut(Vec::new());
    assert!(!parked(&card));
    card.say("state", "idle");
    card.set("interrupted", object(vec![("note", string("n"))]));
    assert!(parked(&card));
    card.set(HELD, Value::Bool(true));
    assert!(!parked(&card));
}

#[test]
fn the_agent_is_told_what_happened_and_never_that_the_person_said_it() {
    assert_ne!(AFTER, CARRY_ON);
    for part in ["restarted", "files", "background command", "ask again"] {
        assert!(AFTER.contains(part), "{part}");
    }
}
