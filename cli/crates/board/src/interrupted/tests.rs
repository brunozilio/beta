use super::{AFTER, goes_on, marked, untouched, waits};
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
fn a_turn_that_waited_on_the_person_or_only_ran_a_command_does_not_go_on() {
    let ask = |status: &str| {
        let fields = vec![("ask", string("permission")), ("status", string(status))];
        item("ask", fields)
    };
    assert!(!goes_on(&cut(vec![spoken("user", "x"), ask("expired")])));
    assert!(goes_on(&cut(vec![spoken("user", "x"), ask("answered")])));
    assert!(goes_on(&cut(vec![ask("expired"), spoken("user", "x")])));
    assert!(!goes_on(&cut(vec![spoken("user", "/usage")])));
    assert!(goes_on(&cut(vec![
        spoken("user", "/fix it"),
        tool("failed")
    ])));
}

#[test]
fn a_turn_cut_again_goes_on_only_when_it_moved_on_and_five_times_at_most() {
    let mut card = cut(vec![tool("done")]);
    again(&mut card, vec![tool("failed"), spoken("text", "hm")]);
    assert!(!goes_on(&card));
    let mut card = cut(Vec::new());
    for _ in 0..4 {
        again(&mut card, vec![tool("done")]);
        assert!(goes_on(&card));
    }
    again(&mut card, vec![tool("done")]);
    assert!(!goes_on(&card));
    card.items_with(|items| items.insert(items.len() - 1, spoken("user", "once more")));
    assert!(goes_on(&card));
}

#[test]
fn a_waiting_task_is_let_go_once_the_person_acts_on_it() {
    let queued = || {
        let mut card = cut(Vec::new());
        marked(&mut card);
        card
    };
    let card = queued();
    assert!(waits(&card) && untouched(&card) && card.is("state", "idle"));
    let note = card.items().last().unwrap();
    assert_eq!(text(note, "text"), "The server restarted");
    assert_eq!(list(&card.0, "items").len(), 1);
    let mut seen = queued();
    seen.push(item("pull", vec![("event", string("reviewed"))]));
    assert!(untouched(&seen));
    let mut said = queued();
    said.push(spoken("user", "wait"));
    let mut opened = queued();
    opened.push(item("pull", vec![("event", string("opened"))]));
    let mut moved = queued();
    moved.say("column", "review");
    let mut held = queued();
    held.set(HELD, Value::Bool(true));
    let mut rewound = queued();
    rewound.items_with(Vec::clear);
    for card in [said, opened, moved, held, rewound] {
        assert!(!untouched(&card), "{}", card.0.to_json());
    }
}

#[test]
fn the_agent_is_told_what_happened_and_never_that_the_person_said_it() {
    assert_ne!(AFTER, CARRY_ON);
    for part in ["restarted", "files", "background command", "ask again"] {
        assert!(AFTER.contains(part), "{part}");
    }
}
