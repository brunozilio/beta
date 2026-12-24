use super::{KEPT, first, had, moved, visited};
use crate::value::{figure, list, object, set, string, text};
use json::Value;

const MINUTE: u64 = 60_000;

fn card(column: &str, stays: Option<Value>) -> Value {
    let mut card = object(vec![("column", string(column))]);
    if let Some(stays) = stays {
        set(&mut card, "stays", stays);
    }
    card
}

fn go(card: &mut Value, column: &str, now: u64) {
    moved(card, column, now);
    set(card, "column", string(column));
}

fn told(card: &Value) -> Vec<(String, u64, Option<u64>)> {
    let figure = |stay: &Value, name| stay.get(name).and_then(Value::as_f64).map(|at| at as u64);
    let each = |stay: &Value| {
        let column = text(stay, "column").to_string();
        (
            column,
            figure(stay, "at").unwrap_or(0),
            figure(stay, "left"),
        )
    };
    list(card, "stays").iter().map(each).collect()
}

#[test]
fn moving_closes_the_stay_in_one_stage_and_opens_the_next() {
    let mut card = card("backlog", Some(first("backlog", 0)));
    go(&mut card, "planning", 5 * MINUTE);
    go(&mut card, "planning", 6 * MINUTE);
    go(&mut card, "working", 9 * MINUTE);
    let wanted = [
        ("backlog".to_string(), 0, Some(5 * MINUTE)),
        ("planning".to_string(), 5 * MINUTE, Some(9 * MINUTE)),
        ("working".to_string(), 9 * MINUTE, None),
    ];
    assert_eq!(told(&card), wanted);
}

#[test]
fn a_move_taken_back_within_a_minute_leaves_the_clock_as_it_was() {
    let mut card = card("review", Some(first("review", 0)));
    go(&mut card, "done", 90 * MINUTE);
    go(&mut card, "review", 90 * MINUTE + 6_000);
    assert_eq!(told(&card), [("review".to_string(), 0, None)]);
    go(&mut card, "done", 100 * MINUTE);
    go(&mut card, "review", 102 * MINUTE);
    let last = ("review".to_string(), 102 * MINUTE, None);
    assert_eq!((told(&card).len(), told(&card).pop()), (3, Some(last)));
}

#[test]
fn a_card_from_before_stays_were_kept_starts_at_its_next_move() {
    let mut old = card("review", None);
    go(&mut old, "review", MINUTE);
    assert!(old.get("stays").is_none());
    go(&mut old, "working", 5 * MINUTE);
    assert_eq!(told(&old), [("working".to_string(), 5 * MINUTE, None)]);
}

#[test]
fn a_move_an_older_version_made_without_recording_it_is_never_timed() {
    let mut card = card("review", Some(first("planning", 0)));
    go(&mut card, "done", 50 * MINUTE);
    assert_eq!(told(&card), [("done".to_string(), 50 * MINUTE, None)]);
}

#[test]
fn the_first_time_it_shipped_is_never_dropped_from_the_record() {
    let mut held = card("review", Some(first("review", 0)));
    go(&mut held, "done", 5 * MINUTE);
    for turn in 0..41 {
        let column = ["working", "review", "done"][turn % 3];
        go(&mut held, column, (10 + 5 * turn as u64) * MINUTE);
    }
    let told = told(&held);
    let shipped = ("done".to_string(), 5 * MINUTE, Some(10 * MINUTE));
    assert_eq!((told.len(), &told[0]), (KEPT, &shipped));
    assert_eq!(told[1].1, 120 * MINUTE);
    assert_eq!(told[KEPT - 1], ("review".to_string(), 210 * MINUTE, None));
}

#[test]
fn a_visit_leaves_the_stay_before_it_as_it_was_however_long_it_took() {
    let mut card = card("review", Some(first("review", 0)));
    go(&mut card, "done", 10 * MINUTE);
    go(&mut card, "working", 60 * MINUTE);
    visited(&mut card);
    go(&mut card, "done", 90 * MINUTE);
    let last = ("done".to_string(), 10 * MINUTE, None);
    assert_eq!((told(&card).len(), told(&card).pop()), (2, Some(last)));
    assert!(had(&card, "review") && !had(&card, "working"));
}

#[test]
fn the_record_is_bounded_and_keeps_what_it_does_not_know() {
    let mut stay = object(vec![("column", string("backlog")), ("at", figure(0))]);
    set(&mut stay, "who", string("ana"));
    let mut held = card("backlog", Some(Value::Array(vec![stay])));
    go(&mut held, "planning", 5 * MINUTE);
    assert_eq!(text(&list(&held, "stays")[0], "who"), "ana");
    for turn in 0..40 {
        let column = ["working", "review"][turn % 2];
        go(&mut held, column, (10 + 5 * turn as u64) * MINUTE);
    }
    assert_eq!(told(&held).len(), KEPT);
    assert_eq!(told(&held).pop().map(|last| last.2), Some(None));
    let shaped = object(vec![("version", figure(2))]);
    let mut newer = card("backlog", Some(shaped.clone()));
    go(&mut newer, "planning", MINUTE);
    assert_eq!(newer.get("stays"), Some(&shaped));
}
