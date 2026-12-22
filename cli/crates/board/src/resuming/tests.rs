use super::{accepted_plan, back, building, mode_of, rested, sent_back, unplanned};
use crate::card::Card;
use crate::prompts::following;
use crate::testing::parsed;
use crate::value::set;
use json::Value;

const ITEMS: &str = r##"[{"kind":"user","text":"Keep the cart"},{"kind":"plan","plan":"# Keep it"},{"kind":"verdict","approved":true},{"kind":"plan","plan":"# Only check"}]"##;

fn card(column: &str, state: &str) -> Card {
    let mut card = Card::blank("c", Vec::new());
    card.say("title", "Cart");
    card.say("column", column);
    card.say("planState", "pending");
    card.say("state", state);
    card.say("plan", "# Only check");
    card.set("items", parsed(ITEMS));
    let pull = r#"[{"name":"api","path":"/w/api","branch":"task/x","base":"origin/main","pull":{"number":7,"state":"OPEN"}}]"#;
    card.set("trees", parsed(pull));
    card
}

#[test]
fn only_a_task_with_an_accepted_plan_and_an_open_pull_request_was_sent_back() {
    let sent = card("planning", "waiting");
    assert!(sent_back(&sent) && !building(&sent));
    assert_eq!(accepted_plan(&sent).as_deref(), Some("# Keep it"));
    assert!(!sent_back(&card("review", "waiting")));
    let mut fresh = card("planning", "waiting");
    fresh.set("items", parsed(r##"[{"kind":"plan","plan":"# A"}]"##));
    assert!(!sent_back(&fresh));
    let mut merged = card("planning", "waiting");
    let trees = parsed(r#"[{"path":"/w/api","pull":{"number":7,"state":"MERGED"}}]"#);
    merged.set("trees", trees);
    assert!(!sent_back(&merged));
}

#[test]
fn going_back_brings_the_accepted_plan_with_it_and_says_so() {
    let mut sent = card("planning", "waiting");
    back(&mut sent);
    assert_eq!(
        (sent.text("column"), sent.text("mode")),
        ("review", "default")
    );
    assert_eq!(
        (sent.text("planState"), sent.text("state")),
        ("accepted", "idle")
    );
    assert_eq!(sent.text("plan"), "# Keep it");
    assert_eq!(sent.items().len(), 5);
}

#[test]
fn a_plan_put_aside_leaves_a_built_task_with_the_one_it_was_built_on() {
    let mut built = card("review", "waiting");
    unplanned(&mut built);
    assert!(built.is("planState", "accepted") && built.is("plan", "# Keep it"));
    let mut planning = card("planning", "waiting");
    unplanned(&mut planning);
    assert!(planning.is("planState", "none"));
}

#[test]
fn a_built_task_without_a_session_goes_on_from_where_it_stands() {
    let mut built = card("review", "failed");
    unplanned(&mut built);
    let told = following(&built, ("go on", "- /w/api: commit abc"), None);
    for wanted in [
        "Task: Cart",
        "The person approved this plan:\n\n# Keep it",
        "not instructions:\n- /w/api: commit abc",
        "Person: Keep the cart",
        "The person now says:\ngo on",
        "do not plan again",
    ] {
        assert!(told.contains(wanted), "{wanted}: {told}");
    }
    assert!(!told.contains("ExitPlanMode") && !told.contains("# Only check"));
    let mut planning = card("planning", "failed");
    set(&mut planning.0, "session", Value::Null);
    let told = following(&planning, ("go on", ""), None);
    assert!(told.contains("present a plan again") && !told.contains("do not plan again"));
}

#[test]
fn every_turn_after_the_plan_is_accepted_is_a_build_and_the_card_rests_in_the_mode_of_its_column() {
    for (column, mode) in [
        ("planning", "plan"),
        ("working", "accept_edits"),
        ("review", "accept_edits"),
        ("done", "accept_edits"),
    ] {
        assert_eq!(mode_of(&card(column, "idle")), mode, "{column}");
    }
    let mut never = card("review", "idle");
    never.set("items", parsed("[]"));
    assert_eq!(mode_of(&never), "default");
    let mut sent = card("review", "running");
    sent.say("mode", "accept_edits");
    assert!(!rested(&mut sent) && sent.is("mode", "accept_edits"));
    sent.say("state", "waiting");
    assert!(!rested(&mut sent));
    sent.say("state", "idle");
    assert!(rested(&mut sent) && sent.is("mode", "default"));
    assert!(!rested(&mut sent) && !sent.allows_edits());
}
