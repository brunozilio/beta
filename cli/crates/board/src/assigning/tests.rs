use super::{
    HAND, answered_priority, answered_type, asked_priority, asked_type, chosen, priority_of,
    type_of,
};
use crate::card::Card;
use crate::testing::parsed;

#[test]
fn a_tracker_s_priority_names_map_to_four_and_anything_else_to_medium() {
    for (given, wanted) in [
        ("Highest", "urgent"),
        ("Blocker", "urgent"),
        ("High", "high"),
        ("Major", "high"),
        (" medium ", "medium"),
        ("Lowest", "low"),
        ("Trivial", "low"),
        ("", "medium"),
        ("None", "medium"),
        ("P2", "medium"),
        ("Whenever", "medium"),
    ] {
        assert_eq!(priority_of(given), wanted, "{given}");
    }
}

#[test]
fn only_one_of_the_four_priorities_is_taken_from_a_request() {
    let asked = |body: &str| asked_priority(&parsed(body));
    assert_eq!(asked("{}"), Ok(None));
    assert_eq!(asked(r#"{"priority":"high"}"#), Ok(Some("high")));
    for wrong in [
        r#"{"priority":"none"}"#,
        r#"{"priority":""}"#,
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
    assert!(card.is("priority", "") && card.unranked());
    card.tracked("high", "bug");
    assert!(card.is("priorityBy", "issue") && card.is("priority", "high"));
    assert!(card.is("taskTypeBy", "issue") && card.is("taskType", "bug"));
    card.tracked("low", "feature");
    assert!(card.is("priority", "low") && card.is("taskType", "feature"));
    card.prioritize("urgent", HAND);
    card.tracked("medium", "bug");
    assert!(card.is("priority", "urgent") && card.is("taskType", "bug"));
    card.sort("task", HAND);
    card.tracked("medium", "feature");
    assert!(card.is("taskType", "task"));
}

#[test]
fn a_tracker_s_type_names_map_to_three_and_anything_else_is_a_task() {
    for (given, wanted) in [
        ("Bug", "bug"),
        (" Defeito ", "bug"),
        ("INCIDENTE", "bug"),
        ("Story", "feature"),
        ("HISTÓRIA", "feature"),
        ("Épico", "feature"),
        ("Melhoria", "feature"),
        ("Task", "task"),
        ("Sub-task", "task"),
        ("Debugging", "task"),
        ("", "task"),
    ] {
        assert_eq!(type_of(given), wanted, "{given}");
    }
}

#[test]
fn only_one_of_the_three_types_is_taken_from_a_request_and_one_wrong_field_refuses_it_whole() {
    let asked = |body: &str| asked_type(&parsed(body));
    assert_eq!(asked("{}"), Ok(None));
    assert_eq!(asked(r#"{"taskType":"bug"}"#), Ok(Some("bug")));
    for wrong in [
        r#"{"taskType":"Bug"}"#,
        r#"{"taskType":""}"#,
        r#"{"taskType":null}"#,
    ] {
        assert!(asked(wrong).unwrap_err().contains("choose a task type"));
    }
    assert!(chosen(&parsed(r#"{"priority":"high","taskType":"epic"}"#)).is_err());
    let mut card = Card::blank("c", Vec::new());
    card.choose(&chosen(&parsed(r#"{"taskType":"feature"}"#)).unwrap());
    assert!(card.is("taskType", "feature") && card.is("taskTypeBy", "hand"));
    assert!(card.is("priority", "") && card.is("priorityBy", ""));
}

#[test]
fn a_card_with_none_of_the_four_priorities_takes_the_usual_one_and_any_other_keeps_its_own() {
    for (given, by, wanted) in [
        ("", "", "medium"),
        ("none", "", "medium"),
        ("none", "hand", "medium"),
        ("urgent", "hand", "urgent"),
        ("low", "agent", "low"),
    ] {
        let mut card = Card::blank("c", Vec::new());
        card.prioritize(given, by);
        card.usual();
        assert!(!card.unranked());
        assert!(
            card.is("priority", wanted) && card.is("priorityBy", by),
            "{given}"
        );
    }
}

#[test]
fn a_suggested_type_fills_only_what_nobody_chose() {
    assert_eq!(answered_type(" Bug "), Some("bug"));
    for strange in ["", "epic", "bug because it said so"] {
        assert_eq!(answered_type(strange), None, "{strange}");
    }
    let mut card = Card::blank("c", Vec::new());
    assert!(card.is("taskType", "") && card.unclassified());
    card.prioritize("low", HAND);
    assert!(card.unclassified());
    assert!(card.suggested_type(Some("bug")) && card.is("taskTypeBy", "agent"));
    assert!(!card.unclassified());
    assert!(!card.suggested_type(Some("task")) && card.is("taskType", "bug"));
    let mut issue = Card::blank("i", Vec::new());
    issue.say("source", "jira");
    assert!(!issue.unclassified() && !issue.suggested_type(Some("bug")));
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
    assert!(!card.suggested(None) && read(&card) == told("", ""));
    card.usual();
    assert_eq!(read(&card), told("medium", ""));
    assert!(card.suggested(Some("high")) && read(&card) == told("high", "agent"));
    assert!(!card.suggested(Some("low")) && read(&card) == told("high", "agent"));
    card.tracked("medium", "task");
    assert_eq!(read(&card), told("medium", "issue"));
    assert!(!card.suggested(Some("urgent")));
    card.prioritize("low", "hand");
    assert!(!card.suggested(Some("urgent")) && read(&card) == told("low", "hand"));
    let mut issue = Card::blank("i", Vec::new());
    issue.say("source", "jira");
    assert!(!issue.suggested(Some("urgent")));
}
