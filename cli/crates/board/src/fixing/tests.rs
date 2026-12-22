use super::prompts::{repairing, resolving};
use super::{REPAIR, RESOLVE, active, dropped, settling, spoken_over, unqueued};
use crate::card::Card;
use crate::guarding::busy;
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
    assert!(told.contains("New commits on the base alone are no reason to merge again"));
    assert!(told.contains("`git merge-tree --write-tree HEAD origin/<base>`"));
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

#[test]
fn a_fix_counts_as_work_until_it_is_pushed_and_is_let_go_when_taken_back() {
    let mut card = card("idle");
    assert!(!card.works() && busy(&card).is_none());
    card.set("fixing", parsed(r#"{"what":"conflict"}"#));
    assert!(settling(&card) && card.works() && busy(&card).is_some());
    let queued = format!(r#"[{{"text":"{RESOLVE}"}}]"#);
    card.set("queued", parsed(&queued));
    dropped(&mut card);
    assert!(active(&card) && !card.works() && busy(&card).is_none());
    card.set("queued", Value::Null);
    unqueued(&mut card, &parsed(r#"{"text":"and rename it"}"#));
    assert!(active(&card));
    unqueued(&mut card, &parsed(&format!(r#"{{"text":"{RESOLVE}"}}"#)));
    assert!(!active(&card) && !card.works());
}
