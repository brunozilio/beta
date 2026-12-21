use super::super::{Folded, expire, fold};
use super::LONGEST;
use crate::testing::parsed;
use crate::value::{text, whole};
use json::Value;

fn folded(events: &[&str]) -> Vec<Value> {
    let (mut items, mut state) = (Vec::new(), Folded::default());
    for event in events {
        fold(&mut items, &parsed(event), &mut state);
    }
    items
}

#[test]
fn reasoning_pieces_join_into_one_thought_that_ends_with_how_long_it_took() {
    let items = folded(&[
        r#"{"type":"thinking","text":"The form "}"#,
        r#"{"type":"thinking","text":"reads the account."}"#,
    ]);
    assert_eq!(items.len(), 1);
    assert_eq!(text(&items[0], "kind"), "thought");
    assert_eq!(text(&items[0], "status"), "running");
    assert_eq!(text(&items[0], "text"), "The form reads the account.");
    assert!(items[0].get("took").is_none());
    let items = folded(&[
        r#"{"type":"thinking","text":"The form "}"#,
        r#"{"type":"thinking","text":"reads it.","last":true}"#,
        r#"{"type":"text","text":"Reading it."}"#,
    ]);
    assert_eq!(items.len(), 2);
    assert_eq!(text(&items[0], "status"), "done");
    assert_eq!(text(&items[0], "text"), "The form reads it.");
    assert!(whole(&items[0], "took").is_some_and(|took| took >= 0));
}

#[test]
fn a_thought_left_open_closes_when_anything_else_comes_or_the_run_ends() {
    let items = folded(&[
        r#"{"type":"thinking","text":"Hm."}"#,
        r#"{"type":"tool_use","name":"Read","input":{}}"#,
    ]);
    assert_eq!(text(&items[0], "status"), "done");
    assert_eq!(text(&items[1], "kind"), "tool");
    let mut items = folded(&[r#"{"type":"thinking","text":"Hm."}"#]);
    expire(&mut items);
    assert_eq!(text(&items[0], "status"), "done");
}

#[test]
fn no_reasoning_shows_nothing_and_an_empty_thought_is_dropped() {
    assert!(folded(&[r#"{"type":"thinking","text":"","last":true}"#]).is_empty());
    let items = folded(&[
        r#"{"type":"thinking","text":"  "}"#,
        r#"{"type":"thinking","text":"","last":true}"#,
    ]);
    assert!(items.is_empty());
}

#[test]
fn two_thoughts_apart_stay_apart_and_a_long_one_is_cut() {
    let items = folded(&[
        r#"{"type":"thinking","text":"First.","last":true}"#,
        r#"{"type":"thinking","text":"Second."}"#,
    ]);
    assert_eq!(items.len(), 2);
    let long = "x".repeat(LONGEST + 50);
    let event = format!(r#"{{"type":"thinking","text":"{long}"}}"#);
    let items = folded(&[&event, r#"{"type":"thinking","text":"more"}"#]);
    assert_eq!(text(&items[0], "text").chars().count(), LONGEST);
}
