use super::{billed, first, turned, woken};
use crate::testing::parsed;
use crate::value::{set, string};
use json::Value;

fn card() -> Value {
    let mut card = parsed(r#"{"state":"idle","session":"s1"}"#);
    set(&mut card, "clock", first());
    card
}

fn moved(card: &mut Value, state: &str, at: u64) {
    turned(card, state, at);
    set(card, "state", string(state));
}

fn told(card: &Value) -> String {
    card.get("clock").map(Value::to_json).unwrap_or_default()
}

#[test]
fn every_turn_counts_however_it_ends_and_waiting_for_a_person_does_not() {
    let mut card = card();
    moved(&mut card, "running", 1_000);
    moved(&mut card, "waiting", 61_000);
    moved(&mut card, "running", 900_000);
    moved(&mut card, "running", 910_000);
    moved(&mut card, "failed", 930_000);
    moved(&mut card, "running", 2_000_000);
    billed(&mut card);
    moved(&mut card, "idle", 2_010_000);
    assert_eq!(told(&card), r#"{"worked":100000}"#);
}

#[test]
fn a_turn_the_server_died_in_leaves_the_time_unknown() {
    let mut card = card();
    woken(&mut card);
    assert_eq!(told(&card), r#"{"worked":0}"#);
    moved(&mut card, "running", 1_000);
    woken(&mut card);
    moved(&mut card, "failed", 9_000_000);
    assert_eq!(told(&card), r#"{"worked":0,"due":true,"lost":true}"#);
}

#[test]
fn a_conversation_left_before_it_told_its_cost_leaves_the_cost_unknown() {
    let mut card = card();
    set(&mut card, "session", string(""));
    moved(&mut card, "running", 0);
    moved(&mut card, "waiting", 0);
    moved(&mut card, "running", 0);
    assert!(!told(&card).contains("unbilled"));
    moved(&mut card, "failed", 0);
    set(&mut card, "session", string("s1"));
    moved(&mut card, "running", 0);
    assert!(!told(&card).contains("unbilled"));
    moved(&mut card, "failed", 0);
    set(&mut card, "session", string(""));
    moved(&mut card, "running", 0);
    billed(&mut card);
    moved(&mut card, "idle", 0);
    assert_eq!(told(&card), r#"{"worked":0,"unbilled":true}"#);
}

#[test]
fn a_task_from_before_the_clock_never_gets_one() {
    let mut old = parsed(r#"{"state":"idle"}"#);
    moved(&mut old, "running", 1_000);
    moved(&mut old, "idle", 2_000);
    billed(&mut old);
    woken(&mut old);
    assert_eq!(old.to_json(), r#"{"state":"idle"}"#);
}
