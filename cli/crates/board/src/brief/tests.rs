use super::*;
use crate::testing::parsed as json_of;

fn texts(brief: &Value) -> Vec<(String, bool)> {
    let each = |one: &Value| {
        (
            text(one, "text").to_string(),
            one.get("done") == Some(&Value::Bool(true)),
        )
    };
    list(brief, "criteria").iter().map(each).collect()
}

fn owned(pairs: &[(&str, bool)]) -> Vec<(String, bool)> {
    pairs
        .iter()
        .map(|(text, done)| (text.to_string(), *done))
        .collect()
}

#[test]
fn a_brief_is_a_problem_and_criteria_with_empty_ones_dropped() {
    let body = json_of(
        r#"{"problem":"  Carts look blank. ","criteria":[{"text":"Says empty","done":true},{"text":"  "},{"text":"Badge shows none"}]}"#,
    );
    let brief = asked(&body).unwrap();
    assert_eq!(text(&brief, "problem"), "Carts look blank.");
    assert_eq!(
        texts(&brief),
        owned(&[("Says empty", true), ("Badge shows none", false)])
    );
}

#[test]
fn a_brief_of_the_wrong_shape_or_size_is_refused() {
    let long = "x".repeat(PROBLEM + 1);
    let many: Vec<String> = (0..=CRITERIA)
        .map(|_| r#"{"text":"a"}"#.to_string())
        .collect();
    for wrong in [
        "null".to_string(),
        r#"{"problem":"a"}"#.to_string(),
        r#"{"problem":7,"criteria":[]}"#.to_string(),
        r#"{"problem":"a","criteria":[{"text":1}]}"#.to_string(),
        r#"{"problem":"a","criteria":[{"text":"a","done":"yes"}]}"#.to_string(),
        format!(r#"{{"problem":"{long}","criteria":[]}}"#),
        format!(r#"{{"problem":"a","criteria":[{}]}}"#, many.join(",")),
        format!(
            r#"{{"problem":"a","criteria":[{{"text":"{}"}}]}}"#,
            "y".repeat(CRITERION + 1)
        ),
    ] {
        assert_eq!(asked(&json_of(&wrong)), Err(BAD.to_string()), "{wrong}");
    }
}

#[test]
fn a_description_gives_its_first_paragraph_and_the_criteria_under_their_heading() {
    let description = "## Context\n\nAn empty cart shows a blank page,\nand people leave.\n\nMore detail here.\n\n## Acceptance criteria\n\n- The empty cart says so.\n- [x] Recently viewed items show.\n\nNotes after.";
    let brief = parsed(description);
    assert_eq!(
        text(&brief, "problem"),
        "An empty cart shows a blank page, and people leave."
    );
    assert_eq!(
        texts(&brief),
        owned(&[
            ("The empty cart says so.", false),
            ("Recently viewed items show.", true)
        ])
    );
}

#[test]
fn without_a_criteria_heading_only_checkboxes_are_criteria() {
    let brief = parsed(
        "Refunds take two days.\n\n- a plain bullet\n- [ ] Refund in full\n* [X] Ledger line",
    );
    assert_eq!(text(&brief, "problem"), "Refunds take two days.");
    assert_eq!(
        texts(&brief),
        owned(&[("Refund in full", false), ("Ledger line", true)])
    );
    assert_eq!(texts(&parsed("Just words.")), Vec::new());
}

#[test]
fn an_issue_fills_the_brief_once_and_never_over_a_person_s() {
    let mut card = Card::blank("a", vec![("description", string("First.\n\nAC:\n1. One"))]);
    from_issue(&mut card);
    assert_eq!(card.text("briefBy"), "issue");
    assert_eq!(criteria(&card), owned(&[("One", false)]));
    card.say("description", "Changed.\n\nAC:\n1. Two");
    from_issue(&mut card);
    assert_eq!(criteria(&card), owned(&[("One", false)]));
    card.say("briefBy", HAND);
    card.set("brief", brief("Mine", Vec::new()));
    from_issue(&mut card);
    assert_eq!(text(card.0.get("brief").unwrap(), "problem"), "Mine");
    assert_eq!(card.text("description"), "Changed.\n\nAC:\n1. Two");
}

#[test]
fn an_issue_without_a_description_leaves_the_brief_to_write() {
    let mut card = Card::blank("a", Vec::new());
    from_issue(&mut card);
    assert_eq!(card.text("briefBy"), "");
    assert!(card.0.get("brief").is_none());
}
