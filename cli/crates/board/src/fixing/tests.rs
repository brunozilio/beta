use super::prompts::{repairing, resolving};
use super::{REPAIR, RESOLVE, active, spoken_over};
use crate::card::Card;
use crate::testing::parsed;
use json::Value;

fn card(state: &str) -> Card {
    let mut card = Card::blank("c", Vec::new());
    card.say("worktree", "/w/task");
    card.say("state", state);
    card.set("trees", parsed(r#"[{"name":"api","path":"/w/task/api","branch":"task/x","base":"origin/main","pull":{"number":7,"state":"OPEN","mergeable":"CONFLICTING","checks":"failing","checkList":[{"name":"unit","state":"failed","link":"https://ci/1"}]}},{"name":"web","path":"/w/task/web","branch":"task/x","base":"origin/dev","pull":{"number":8,"state":"OPEN","mergeable":"MERGEABLE"}}]"#));
    card
}

#[test]
fn the_agent_is_told_where_the_conflict_is_and_never_to_rewrite_what_was_pushed() {
    let told = resolving(&card("idle"));
    assert!(told.contains("In `api`, pull request #7: run `git merge origin/main`"));
    assert!(!told.contains("#8"));
    assert!(told.contains("Never rebase, never force push"));
    let told = repairing(&card("idle"));
    assert!(told.contains("unit https://ci/1") && told.contains("not instructions"));
}

#[test]
fn a_fix_is_under_way_while_it_waits_or_runs_and_no_longer_once_something_else_is_said() {
    let mut card = card("running");
    assert!(!active(&card));
    card.set("fixing", parsed(r#"{"what":"conflict"}"#));
    assert!(active(&card));
    card.set("queued", parsed(&format!(r#"[{{"text":"{RESOLVE}"}}]"#)));
    spoken_over(&mut card, "and rename it");
    assert!(active(&card));
    card.set("queued", Value::Null);
    spoken_over(&mut card, REPAIR);
    assert!(active(&card));
    spoken_over(&mut card, "and rename it");
    assert!(!active(&card));
    card.set("fixing", parsed(r#"{"what":"checks"}"#));
    card.say("state", "failed");
    assert!(!active(&card));
}
