use super::{agent, answered_priority, asked_assignee, asked_priority, matched, priority_of};
use crate::card::Card;
use crate::jira::Assigned;
use crate::roster::Known;
use crate::testing::parsed;
use crate::value::text;
use json::Value;

fn known(id: &str, name: &str) -> Known {
    Known {
        id: id.to_string(),
        name: name.to_string(),
    }
}

fn assigned(account: &str, name: &str, email: &str) -> Assigned {
    Assigned {
        account: account.to_string(),
        name: name.to_string(),
        email: email.to_string(),
    }
}

fn people() -> Vec<Known> {
    vec![
        known("sso:1", "Ana@Acme.test"),
        known("bia", "bia"),
        known("sso:2", "twin@acme.test"),
        known("sso:3", "twin@acme.test"),
    ]
}

#[test]
fn a_tracker_s_priority_names_map_to_five_and_anything_else_to_none() {
    for (given, wanted) in [
        ("Highest", "urgent"),
        ("Blocker", "urgent"),
        ("High", "high"),
        ("Major", "high"),
        (" medium ", "medium"),
        ("Lowest", "low"),
        ("Trivial", "low"),
        ("", "none"),
        ("P2", "none"),
        ("Whenever", "none"),
    ] {
        assert_eq!(priority_of(given), wanted, "{given}");
    }
}

#[test]
fn only_one_of_the_five_priorities_is_taken_from_a_request() {
    let asked = |body: &str| asked_priority(&parsed(body));
    assert_eq!(asked("{}"), Ok(None));
    assert_eq!(asked(r#"{"priority":"high"}"#), Ok(Some("high")));
    assert_eq!(asked(r#"{"priority":"none"}"#), Ok(Some("none")));
    for wrong in [
        r#"{"priority":"HIGH"}"#,
        r#"{"priority":3}"#,
        r#"{"priority":null}"#,
    ] {
        assert!(
            asked(wrong).unwrap_err().contains("choose a priority"),
            "{wrong}"
        );
    }
}

#[test]
fn an_assignee_is_a_person_the_caller_may_assign_or_nobody() {
    let people = people();
    let tracked = vec!["Marina".to_string()];
    let asked = |body: &str| asked_assignee(&parsed(body), (&people, &tracked));
    assert_eq!(asked("{}"), Ok(None));
    assert_eq!(asked(r#"{"assignee":""}"#), Ok(Some(Value::Null)));
    assert_eq!(asked(r#"{"assignee":null}"#), Ok(Some(Value::Null)));
    let chosen = asked(r#"{"assignee":"bia"}"#).unwrap().unwrap();
    assert_eq!(chosen.to_json(), r#"{"id":"bia","name":"bia"}"#);
    assert!(
        asked(r#"{"assignee":"eve"}"#)
            .unwrap_err()
            .contains("choose someone")
    );
    assert!(
        asked(r#"{"assignee":["bia"]}"#)
            .unwrap_err()
            .contains("person's id")
    );
    let named = asked(r#"{"assignee":{"name":"Marina"}}"#).unwrap().unwrap();
    assert_eq!(named.to_json(), r#"{"id":"","name":"Marina"}"#);
    assert!(
        asked(r#"{"assignee":{"id":"bia"}}"#)
            .unwrap_err()
            .contains("no longer on an issue")
    );
}

#[test]
fn the_agent_is_assigned_by_its_id_and_named_after_the_brand_even_for_someone_alone() {
    let alone = vec![known("carla", "carla")];
    let asked = asked_assignee(&parsed(r#"{"assignee":"agent"}"#), (&alone, &[]));
    let chosen = asked.unwrap().unwrap();
    assert_eq!(chosen, agent());
    assert_eq!(text(&chosen, "id"), "agent");
    assert_eq!(text(&chosen, "name"), toolbox::brand::title());
    for wrong in [r#"{"assignee":"Agent"}"#, r#"{"assignee":{"id":"agent"}}"#] {
        assert!(
            asked_assignee(&parsed(wrong), (&alone, &[])).is_err(),
            "{wrong}"
        );
    }
}

#[test]
fn a_tracker_s_assignee_is_matched_by_the_importer_s_own_account_or_a_single_email() {
    let people = people();
    let mine = ("acc-9".to_string(), known("olga", "olga"));
    let own = matched(&assigned("acc-9", "Olga O.", ""), &people, Some(&mine));
    assert_eq!(text(&own, "id"), "olga");
    let by_mail = matched(
        &assigned("acc-1", "Ana", "ana@acme.test"),
        &people,
        Some(&mine),
    );
    assert_eq!(text(&by_mail, "id"), "sso:1");
    let twins = matched(&assigned("acc-2", "Twin", "twin@acme.test"), &people, None);
    assert_eq!(twins.to_json(), r#"{"id":"","name":"Twin"}"#);
    let named_alike = matched(&assigned("acc-3", "bia", ""), &people, None);
    assert_eq!(named_alike.to_json(), r#"{"id":"","name":"bia"}"#);
    let empty = matched(
        &assigned("", "", ""),
        &people,
        Some(&("".to_string(), known("x", "x"))),
    );
    assert_eq!(empty, Value::Null);
}

#[test]
fn a_value_set_by_hand_is_never_overwritten_by_the_tracker_or_a_pull_request() {
    let mut card = Card::blank("c1", Vec::new());
    assert_eq!(card.0.get("assignee"), Some(&Value::Null));
    assert!(card.is("priority", "none"));
    card.tracked(known("bia", "bia").value(), "high");
    assert!(card.is("assigneeBy", "issue") && card.is("priority", "high"));
    card.tracked(Value::Null, "low");
    assert_eq!(card.0.get("assignee"), Some(&Value::Null));
    assert!(card.is("priority", "low"));
    card.assign(known("ana", "ana").value(), super::HAND);
    card.prioritize("urgent", super::HAND);
    card.tracked(known("bia", "bia").value(), "medium");
    card.opened_by(Some(known("olga", "olga")));
    assert_eq!(text(card.0.get("assignee").unwrap(), "id"), "ana");
    assert!(card.is("priority", "urgent"));
    card.assign(Value::Null, super::HAND);
    card.opened_by(Some(known("olga", "olga")));
    assert_eq!(card.0.get("assignee"), Some(&Value::Null));
}

#[test]
fn whoever_opened_the_pull_request_is_the_default_until_the_tracker_names_someone() {
    let mut card = Card::blank("c1", Vec::new());
    card.opened_by(None);
    assert_eq!(card.0.get("assignee"), Some(&Value::Null));
    card.opened_by(Some(known("olga", "olga")));
    assert!(card.is("assigneeBy", "pull"));
    card.tracked(Value::Null, "none");
    assert_eq!(text(card.0.get("assignee").unwrap(), "id"), "olga");
    card.opened_by(Some(known("rui", "rui")));
    assert_eq!(text(card.0.get("assignee").unwrap(), "id"), "olga");
    card.tracked(known("bia", "bia").value(), "none");
    assert!(card.is("assigneeBy", "issue"));
}

#[test]
fn a_suggested_priority_gives_way_to_the_person_and_the_tracker_and_never_replaces_theirs() {
    assert_eq!(answered_priority(" High "), Some("high"));
    for strange in ["none", "", "critical", "high because it said so"] {
        assert_eq!(answered_priority(strange), None, "{strange}");
    }
    let read = |card: &Card| {
        let part = |name: &str| card.text(name).to_string();
        (part("priority"), part("priorityBy"))
    };
    let told = |priority: &str, by: &str| (priority.to_string(), by.to_string());
    let mut card = Card::blank("c", Vec::new());
    assert!(!card.suggested(None) && read(&card) == told("none", ""));
    assert!(card.suggested(Some("high")) && read(&card) == told("high", "agent"));
    assert!(!card.suggested(Some("low")) && read(&card) == told("high", "agent"));
    card.tracked(Value::Null, "medium");
    assert_eq!(read(&card), told("medium", "issue"));
    assert!(!card.suggested(Some("urgent")));
    card.prioritize("none", "hand");
    assert!(!card.suggested(Some("urgent")) && read(&card) == told("none", "hand"));
    let mut issue = Card::blank("i", Vec::new());
    issue.say("source", "jira");
    assert!(!issue.suggested(Some("urgent")));
}
