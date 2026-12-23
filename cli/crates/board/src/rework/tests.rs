use super::{KEPT, leaves, left_done, merged, returning};
use crate::card::Card;
use crate::value::{object, set, string};
use json::Value;

fn card(column: &str) -> Card {
    Card(object(vec![
        ("column", string(column)),
        ("planState", string("accepted")),
        ("state", string("idle")),
    ]))
}

fn reworked(from: &str) -> Card {
    let mut card = card("working");
    set(&mut card.0, KEPT, object(vec![("from", string(from))]));
    card
}

#[test]
fn only_a_built_task_leaves_review_or_done() {
    assert!(leaves(&card("review")) && leaves(&card("done")));
    assert!(!leaves(&card("working")) && !leaves(&card("planning")));
    let mut unplanned = card("review");
    unplanned.say("planState", "none");
    assert!(!leaves(&unplanned));
}

#[test]
fn a_task_goes_back_once_its_agent_rests() {
    assert!(returning(&reworked("review")));
    for state in ["running", "waiting"] {
        let mut card = reworked("review");
        card.say("state", state);
        assert!(!returning(&card));
    }
    assert!(!returning(&card("working")));
}

#[test]
fn a_column_chosen_meanwhile_stands() {
    let mut card = reworked("done");
    assert!(left_done(&card));
    card.say("column", "working");
    assert!(left_done(&card));
    card.say("column", "review");
    assert!(!left_done(&card) && !returning(&card));
}

#[test]
fn a_task_is_merged_when_every_pull_request_is() {
    let tree = |state: &str| object(vec![("pull", object(vec![("state", string(state))]))]);
    let mut card = card("done");
    assert!(!merged(&card));
    card.set("trees", Value::Array(vec![tree("MERGED"), tree("MERGED")]));
    assert!(merged(&card));
    card.set("trees", Value::Array(vec![tree("MERGED"), tree("OPEN")]));
    assert!(!merged(&card));
}
