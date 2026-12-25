use super::{Following, followed, wait};
use crate::card::Card;
use crate::testing::parsed;
use json::Value;

fn card(pull: &str) -> Card {
    let fields = vec![
        ("worktree", Value::String("/w".to_string())),
        ("pull", parsed(pull)),
    ];
    Card::blank("c", fields)
}

const OPEN: &str = r#"{"state":"OPEN","mergeable":"MERGEABLE","checks":"passing"}"#;

#[test]
fn a_pull_request_is_looked_at_soon_after_a_push_and_often_while_unsettled() {
    let settled = card(OPEN);
    let waits: Vec<_> = (0..4).map(|tries| wait(tries, &settled)).collect();
    assert_eq!(waits, [Some(5_000), Some(10_000), Some(20_000), None]);
    let running = card(r#"{"state":"OPEN","mergeable":"MERGEABLE","checks":"pending"}"#);
    let unknown = card(r#"{"state":"OPEN","mergeable":"UNKNOWN","checks":""}"#);
    for card in [&running, &unknown] {
        assert_eq!(wait(3, card), Some(15_000));
    }
    assert_eq!(wait(60, &unknown), None);
    assert_eq!(wait(60, &running), Some(15_000));
    assert_eq!(wait(400, &running), None);
    assert_eq!(wait(0, &card(r#"{"state":"MERGED"}"#)), None);
    assert_eq!(wait(0, &card("null")), None);
}

#[test]
fn one_that_could_not_be_read_goes_back_to_the_slow_round() {
    let following = Following::default();
    let unknown = card(r#"{"state":"OPEN","mergeable":"UNKNOWN"}"#);
    following.soon("c");
    following.looked(&unknown, true);
    assert!(following.held(|all| all.contains_key("c")));
    following.looked(&unknown, false);
    assert!(!following.held(|all| all.contains_key("c")));
    following.looked(&unknown, true);
    assert!(following.held(|all| all.contains_key("c")));
    following.looked(&card(OPEN), true);
    assert!(!following.held(|all| all.contains_key("c")));
}

#[test]
fn nothing_is_asked_about_a_closed_pull_request() {
    assert!(followed(&card(OPEN)));
    assert!(followed(&card(r#"{"state":"MERGED"}"#)));
    assert!(!followed(&card(r#"{"state":"CLOSED"}"#)));
    assert!(!followed(&card("null")));
}

#[test]
fn a_task_shipped_by_hand_keeps_its_open_pull_request_followed() {
    let shipped = |pull: &str| {
        let mut card = card(pull);
        card.say("column", "done");
        card
    };
    assert!(followed(&shipped(OPEN)));
    assert!(!followed(&shipped(r#"{"state":"MERGED"}"#)));
    assert!(!followed(&shipped(r#"{"state":"CLOSED"}"#)));
}
