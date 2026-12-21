use super::*;
use crate::testing::parsed;

fn kinds(found: &[Value]) -> Vec<(String, String)> {
    let by = |each: &Value| {
        each.get("by")
            .map_or(String::new(), |by| text(by, "name").to_string())
    };
    found
        .iter()
        .map(|each| (text(each, "event").to_string(), by(each)))
        .collect()
}

#[test]
fn an_opened_pull_request_keeps_its_number_link_and_counts() {
    let pull = parsed(r#"{"number":482,"url":"https://x/482","additions":412,"deletions":96}"#);
    let tree = parsed(r#"{"name":"payments"}"#);
    let made = opened(&pull, &tree);
    assert_eq!(text(&made, "kind"), "pull");
    assert_eq!(text(&made, "event"), "opened");
    assert_eq!(made.get("number").and_then(Value::as_f64), Some(482.0));
    assert_eq!(made.get("added").and_then(Value::as_f64), Some(412.0));
    assert_eq!(text(&made, "repo"), "payments");
}

#[test]
fn each_new_review_and_the_merge_become_one_event_each() {
    let known =
        parsed(r#"{"number":1,"state":"OPEN","reviews":[{"by":"rafa","state":"COMMENTED"}]}"#);
    let seen = parsed(
        r#"{"number":1,"state":"MERGED","reviews":[{"by":"rafa","state":"COMMENTED"},{"by":"marina","state":"APPROVED"},{"by":"bot","state":"DISMISSED"}]}"#,
    );
    let found = learned(&known, &seen, &Value::Null);
    let wanted = [("approved", "marina"), ("merged", "")];
    let wanted: Vec<(String, String)> = wanted
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    assert_eq!(kinds(&found), wanted);
}

#[test]
fn a_review_that_changes_its_verdict_is_heard_again() {
    let known = parsed(r#"{"state":"OPEN","reviews":[{"by":"rafa","state":"CHANGES_REQUESTED"}]}"#);
    let seen = parsed(r#"{"state":"OPEN","reviews":[{"by":"rafa","state":"APPROVED"}]}"#);
    assert_eq!(
        kinds(&learned(&known, &seen, &Value::Null))[0].0,
        "approved"
    );
}

#[test]
fn nothing_new_is_nothing_learned() {
    let seen = parsed(r#"{"state":"MERGED","reviews":[{"by":"rafa","state":"APPROVED"}]}"#);
    assert!(learned(&seen, &seen, &Value::Null).is_empty());
}
