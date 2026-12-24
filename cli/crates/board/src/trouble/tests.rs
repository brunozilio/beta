use super::noticed;
use crate::card::Card;
use crate::testing::parsed;
use crate::value::{list, text};

fn seen(card: &mut Card, pull: &str) -> bool {
    let trees = format!(r#"[{{"name":"api","base":"origin/main","pull":{pull}}}]"#);
    card.set("trees", parsed(&trees));
    noticed(card)
}

fn events(card: &Card) -> Vec<(String, bool)> {
    let items = card.items().iter();
    items
        .map(|each| {
            (
                text(each, "event").to_string(),
                each.get("settled").is_some(),
            )
        })
        .collect()
}

fn event(name: &str, settled: bool) -> (String, bool) {
    (name.to_string(), settled)
}

#[test]
fn a_conflict_is_one_event_until_github_says_it_is_clean() {
    let mut card = Card::blank("c", Vec::new());
    assert!(!seen(
        &mut card,
        r#"{"number":1,"state":"OPEN","mergeable":"UNKNOWN"}"#
    ));
    let bad = r#"{"number":1,"state":"OPEN","mergeable":"CONFLICTING"}"#;
    assert!(seen(&mut card, bad));
    assert!(!seen(&mut card, bad));
    assert_eq!(text(&card.items()[0], "base"), "main");
    assert!(!seen(
        &mut card,
        r#"{"number":1,"state":"OPEN","mergeable":"UNKNOWN"}"#
    ));
    assert_eq!(events(&card), [event("conflict", false)]);
    assert!(seen(
        &mut card,
        r#"{"number":1,"state":"OPEN","mergeable":"MERGEABLE"}"#
    ));
    assert_eq!(events(&card), [event("conflict", true)]);
    assert!(seen(&mut card, bad));
    assert_eq!(
        events(&card),
        [event("conflict", true), event("conflict", false)]
    );
}

#[test]
fn a_failing_check_names_what_failed_and_is_settled_when_they_pass() {
    let mut card = Card::blank("c", Vec::new());
    let failing = |name: &str| {
        format!(
            r#"{{"number":1,"state":"OPEN","mergeable":"MERGEABLE","checks":"failing","checkList":[{{"name":"{name}","state":"failed","link":"https://x/1"}},{{"name":"fine","state":"passed","link":""}}]}}"#
        )
    };
    assert!(seen(&mut card, &failing("test")));
    assert!(seen(&mut card, &failing("lint")));
    let checks = list(&card.items()[0], "checks");
    assert_eq!((checks.len(), text(&checks[0], "name")), (1, "lint"));
    assert!(!seen(
        &mut card,
        r#"{"number":1,"state":"OPEN","mergeable":"MERGEABLE","checks":"pending"}"#
    ));
    assert!(seen(
        &mut card,
        r#"{"number":1,"state":"OPEN","mergeable":"MERGEABLE","checks":"passing","checksRan":1}"#
    ));
    assert_eq!(events(&card), [event("checksFailed", true)]);
}

#[test]
fn a_pull_request_that_is_over_leaves_nothing_open() {
    let mut card = Card::blank("c", Vec::new());
    seen(
        &mut card,
        r#"{"number":1,"state":"OPEN","mergeable":"CONFLICTING","checks":"failing"}"#,
    );
    assert!(seen(
        &mut card,
        r#"{"number":1,"state":"CLOSED","mergeable":"UNKNOWN"}"#
    ));
    assert!(events(&card).iter().all(|(_, settled)| *settled));
    assert!(!seen(&mut card, "null"));
}
