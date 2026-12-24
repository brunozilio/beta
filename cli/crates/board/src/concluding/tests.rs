use super::{built, over, reviews, skipped, waited};
use crate::card::{Card, item};
use crate::testing::parsed;
use crate::value::string;

const TREE: &str = r#"[{"name":"","path":"/w","pull":null}]"#;

fn card(fields: &[(&'static str, &str)]) -> Card {
    let mut card = Card::blank("a", Vec::new());
    let usual = [
        ("trees", TREE),
        ("column", r#""review""#),
        ("state", r#""idle""#),
        ("worktree", r#""/w""#),
        ("planState", r#""accepted""#),
        ("added", "2"),
    ];
    for (name, value) in usual.iter().chain(fields) {
        card.set(name, parsed(value));
    }
    card.push(item("result", vec![("text", string("Built"))]));
    card
}

const READ: &str =
    r#"{"state":"done","print":"p","left":0,"skipped":[],"findings":[{"state":"ignored"}]}"#;

#[test]
fn the_review_ends_when_somebody_finishes_it_or_a_model_finds_nothing_in_the_changes_as_they_are() {
    let open = ("gate", r#"{"print":"p"}"#);
    assert!(!over(&card(&[open])) && reviews(&card(&[open])));
    let done = ("gate", r#"{"print":"p","done":"p"}"#);
    assert!(over(&card(&[done])));
    assert!(over(&card(&[open, ("opinion", READ)])));
    for other in [
        ("state", r#""running""#),
        ("column", r#""working""#),
        ("trees", "[]"),
        ("pull", r#"{"state":"OPEN"}"#),
        ("gate", r#"{"print":"new","done":"p"}"#),
        ("gate", r#"{"print":"","done":""}"#),
        ("gate", "null"),
    ] {
        assert!(!over(&card(&[done, other])), "{other:?}");
    }
    for (from, to) in [
        ("ignored", "open"),
        ("ignored", "sent"),
        (r#""left":0"#, r#""left":1"#),
        (r#""skipped":[]"#, r#""skipped":["b"]"#),
        (r#""print":"p""#, r#""print":"old""#),
        (r#""state":"done""#, r#""state":"failed""#),
    ] {
        let read = READ.replace(from, to);
        assert!(!over(&card(&[open, ("opinion", &read)])), "{read}");
    }
}

#[test]
fn only_a_task_built_before_this_with_changes_and_no_pull_request_is_put_in_review() {
    let working = ("column", r#""working""#);
    assert!(waited(&card(&[working])) && waited(&card(&[])));
    for other in [
        ("gate", r#"{"print":""}"#),
        ("state", r#""failed""#),
        ("planState", r#""none""#),
        ("trees", "[]"),
        ("trees", r#"[{"path":"/w","pull":{"state":"OPEN"}}]"#),
        ("added", "0"),
        ("jobs", r#"[{"state":"running"}]"#),
        ("column", r#""done""#),
        ("items", r#"[{"kind":"result"},{"kind":"user"}]"#),
    ] {
        let mut card = card(&[working]);
        card.set(other.0, parsed(other.1));
        assert!(!waited(&card), "{other:?}");
    }
}

#[test]
fn opening_before_the_review_ends_is_skipping_it() {
    assert!(skipped(&card(&[("column", r#""working""#)])));
    assert!(skipped(&card(&[("gate", r#"{"print":"p"}"#)])));
    assert!(!skipped(&card(&[("gate", r#"{"print":"p","done":"p"}"#)])));
}

#[test]
fn the_pull_request_tells_what_was_built_and_not_the_last_fix() {
    let mut card = card(&[]);
    assert_eq!(built(&card), "Built");
    card.push(item("verdict", vec![("approved", parsed("true"))]));
    for said in ["", "By region", "Fixed the test"] {
        card.push(item("result", vec![("text", string(said))]));
    }
    assert_eq!(built(&card), "By region");
    let starts = item(
        "note",
        vec![("text", string("Branch b-2 from main in api"))],
    );
    card.say("lap", crate::value::text(&starts, "id"));
    card.push(starts);
    for said in ["", "Rounds the total", "Fixed the test again"] {
        card.push(item("result", vec![("text", string(said))]));
    }
    assert_eq!(built(&card), "Rounds the total");
}
