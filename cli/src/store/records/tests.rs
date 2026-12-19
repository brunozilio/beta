use super::super::kept;
use super::fingerprint;
use crate::metrics::{Ended, Turn, turn_json};
use sdk::spend::call_json;
use testkit::{Memory, said};

#[test]
fn the_place_and_the_folders_are_kept_once_each_apart_from_the_calls() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    store.place("0001-a", "/work").unwrap();
    store.place("0001-a", "/work").unwrap();
    store.widened("0001-a", "/srv/api").unwrap();
    store.widened("0001-a", "/srv/api").unwrap();
    assert_eq!(store.placed("0001-a").as_deref(), Some("/work"));
    assert_eq!(store.folders("0001-a"), ["/srv/api".to_string()]);
    assert_eq!(store.records("0001-a").len(), 2);
    assert!(store.calls("0001-a").is_empty());
    assert!(store.place("../x", "/work").is_err());
}

#[test]
fn a_usage_line_sits_under_the_message_its_turn_ended_on_while_that_message_is_unchanged() {
    let files = Memory::default();
    let store = kept(&files, "/home");
    let messages = vec![said("first"), said("second")];
    let call = sdk::spend::Call {
        part: "main".to_string(),
        model: "m".to_string(),
        at: 1_500,
        took: 10,
        usage: sdk::Usage::default(),
        cost: None,
        task: None,
    };
    store.spend("0001-a", &call_json(&call)).unwrap();
    let turn = |last: String| Turn {
        at: 2_000,
        took: 1_000,
        ended: Some(Ended { messages: 2, last }),
        ..Turn::default()
    };
    store
        .spend("0001-a", &turn_json(&turn(fingerprint(&messages[1]))))
        .unwrap();
    let tallies = store.tallies("0001-a", &messages);
    assert_eq!(tallies.len(), 1);
    assert_eq!((tallies[0].after, tallies[0].spent.calls), (1, 1));
    assert!(store.tallies("0001-a", &messages[..1]).is_empty());
    let rewritten = vec![said("first"), said("changed")];
    assert!(store.tallies("0001-a", &rewritten).is_empty());
}
