use super::{found, reckoned, usage};
use crate::card::Card;
use crate::testing::{Scratch, parsed};
use crate::value::string;
use json::Value;

const KEPT: &str = concat!(
    r#"{"record":"place","root":"/w"}"#,
    "\n",
    r#"{"part":"main","model":"p:m","at":1,"input":9,"cache_read":800,"cache_write":91,"output":40,"cost":0.5}"#,
    "\n{cut\n",
    r#"{"part":"explore-1","model":"p:m","at":2,"input":100,"output":10,"cost":0.25}"#,
    "\n"
);

fn affected() -> Card {
    let mut card = Card::blank("c", vec![("session", string("17-aB_1"))]);
    let spent = r#"{"input":638,"output":22,"cost":0.0001,"sessions":[{"id":"title","input":638,"output":22,"cost":0.0001}]}"#;
    card.set("spent", parsed(spent));
    card.set("clock", parsed(r#"{"worked":5,"due":true}"#));
    card
}

#[test]
fn a_task_whose_program_never_told_its_turn_takes_the_figures_its_session_kept() {
    let home = Scratch::new("reckoning");
    home.write("sessions/17-aB_1.usage", KEPT);
    let mut card = affected();
    let kept = found(&home.0, &card);
    reckoned(&mut card, kept);
    let spent = card.0.get("spent").unwrap();
    let count = |name: &str| spent.get(name).and_then(Value::as_f64);
    assert_eq!(
        (count("input"), count("output")),
        (Some(1638.0), Some(72.0))
    );
    assert_eq!(count("cost"), Some(0.7501));
    assert!(found(&home.0, &card).is_empty());
}

#[test]
fn a_session_that_kept_nothing_or_whose_name_is_no_name_changes_nothing() {
    let home = Scratch::new("reckoning-none");
    home.write("a.usage", KEPT);
    home.write("sessions/empty.usage", "");
    for id in ["gone", "empty", "../a", ""] {
        assert_eq!(usage(&home.0, id), None, "{id}");
    }
    let mut card = affected();
    let before = card.0.clone();
    assert!(found(&home.0, &card).is_empty());
    reckoned(&mut card, Vec::new());
    assert_eq!(card.0, before);
}

const UNPRICED: &str = r#"{"part":"main","model":"p:new","at":1,"input":56,"cache_read":2700000,"cache_write":180000,"output":53217}"#;

#[test]
fn a_card_corrected_by_the_other_measure_is_corrected_again_and_an_unknown_cost_stays_unknown() {
    let home = Scratch::new("reckoning-again");
    home.write("sessions/own.usage", UNPRICED);
    let mut card = Card::blank("c", vec![("session", string("own"))]);
    let spent = r#"{"input":694,"output":53239,"cost":0.0001,"sessions":[{"id":"title","input":638,"output":22,"cost":0.0001},{"id":"own","input":56,"output":53217,"cost":0}]}"#;
    card.set("spent", parsed(spent));
    card.set("clock", parsed(r#"{"worked":5}"#));
    let kept = found(&home.0, &card);
    assert_eq!(kept.len(), 1);
    reckoned(&mut card, kept);
    let spent = card.0.get("spent").unwrap();
    assert_eq!(
        spent.get("input").and_then(Value::as_f64),
        Some(2_880_694.0)
    );
    assert_eq!(spent.get("cost"), Some(&Value::Null));
    assert!(found(&home.0, &card).is_empty());
}
