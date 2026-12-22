use super::{owing, reckoned, usage};
use crate::card::Card;
use crate::testing::{Scratch, parsed};
use crate::value::string;
use json::Value;

const KEPT: &str = concat!(
    r#"{"record":"place","root":"/w"}"#,
    "\n",
    r#"{"part":"main","model":"p:m","at":1,"input":900,"output":40,"cost":0.5}"#,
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
    assert!(owing(&card));
    let kept = usage(&home.0, card.text("session"));
    reckoned(&mut card, kept);
    let spent = card.0.get("spent").unwrap();
    let count = |name: &str| spent.get(name).and_then(Value::as_f64);
    assert_eq!(
        (count("input"), count("output")),
        (Some(1638.0), Some(72.0))
    );
    assert_eq!(count("cost"), Some(0.7501));
    assert!(!owing(&card));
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
    reckoned(&mut card, None);
    assert_eq!(card.0, before);
}
