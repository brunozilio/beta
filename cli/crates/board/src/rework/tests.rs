use super::{
    KEPT, awaits, behind, delivered, leaves, left, left_done, left_waiting, merged, record,
    returning, unstarted, unwaited,
};
use crate::card::Card;
use crate::lanes::queued;
use crate::value::{object, set, string, text};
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

fn waiting(mut card: Card) -> Card {
    let held = vec![("name", string("working")), ("text", string("go"))];
    card.set("lane", object(held));
    card
}

#[test]
fn a_task_sent_to_build_by_its_place_in_the_queue_keeps_the_place_and_where_it_was() {
    for from in ["review", "done"] {
        let mut card = waiting(card(from));
        assert!(behind(&card));
        left(&mut card);
        assert!(card.is("column", "working") && queued(&card));
        assert_eq!(text(record(&card).unwrap(), "from"), from);
        assert!(unstarted(&card) && !behind(&card) && !returning(&card));
    }
}

#[test]
fn a_piece_goes_to_build_too_and_back_when_its_message_leaves_the_queue() {
    let mut piece = waiting(card("review"));
    piece.say("planState", "none");
    assert!(!behind(&piece));
    piece.say("making", "document");
    assert!(behind(&piece) && !leaves(&piece));
    left(&mut piece);
    assert!(piece.is("column", "working") && queued(&piece));
    unwaited(&mut piece);
    assert!(piece.is("column", "review") && record(&piece).is_none());
}

#[test]
fn a_task_moved_by_hand_as_the_queue_is_looked_at_stays_where_it_was_put() {
    let mut piece = card("review");
    piece.say("planState", "none");
    piece.say("making", "document");
    for found in [card("review"), piece] {
        let mut card = waiting(found);
        assert!(awaits(&card));
        card.say("column", "done");
        left_waiting(&mut card);
        assert!(card.is("column", "done") && !queued(&card) && record(&card).is_none());
        let mut card = waiting(card);
        left_waiting(&mut card);
        assert!(card.is("column", "working") && queued(&card));
    }
}

#[test]
fn a_pull_request_opened_while_a_message_waits_does_not_take_its_place() {
    let mut card = waiting(card("review"));
    left(&mut card);
    delivered(&mut card);
    assert!(card.is("column", "working") && queued(&card));
    let mut card = reworked("review");
    delivered(&mut card);
    assert!(card.is("column", "review") && record(&card).is_none());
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
