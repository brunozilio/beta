use super::{HAND, answered_priority, asked_priority, priority_of};
use crate::card::Card;
use crate::testing::parsed;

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
fn a_priority_set_by_hand_is_never_overwritten_by_the_tracker() {
    let mut card = Card::blank("c1", Vec::new());
    assert!(card.is("priority", "none"));
    card.tracked("high");
    assert!(card.is("priorityBy", "issue") && card.is("priority", "high"));
    card.tracked("low");
    assert!(card.is("priority", "low"));
    card.prioritize("urgent", HAND);
    card.tracked("medium");
    assert!(card.is("priority", "urgent"));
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
    card.tracked("medium");
    assert_eq!(read(&card), told("medium", "issue"));
    assert!(!card.suggested(Some("urgent")));
    card.prioritize("none", "hand");
    assert!(!card.suggested(Some("urgent")) && read(&card) == told("none", "hand"));
    let mut issue = Card::blank("i", Vec::new());
    issue.say("source", "jira");
    assert!(!issue.suggested(Some("urgent")));
}
