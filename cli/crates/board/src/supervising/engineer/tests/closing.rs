use super::super::cases::{needs, quiet};
use super::super::{Held, source};
use super::{NOW, cases, failed, fails, holding, own};
use crate::card::Card;
use crate::lanes::tests::opened;
use crate::supervising::engineer::cases::{CARD, CLOSED};
use crate::testing::{Scratch, card};
use crate::value::{figure, set, string, text, whole};
use json::Value;

const DAYS: u64 = 3 * 24 * 60 * 60 * 1000;
const BOTH: &str = "give command or ws, not both";

#[test]
fn a_guardrail_that_stopped_failures_counts_in_the_case_of_what_failed() {
    let found = cases(vec![
        failed("1", "Monitor", BOTH, ""),
        failed(
            "2",
            "Monitor",
            "blocked by the retry guardrail: this exact call just failed",
            "",
        ),
        failed(
            "3",
            "Monitor",
            "blocked by the failures guardrail: the last 5 calls all failed",
            "",
        ),
    ]);
    assert_eq!(found.len(), 1);
    assert_eq!(whole(&found[0], "times"), Some(3));
    assert_eq!(text(&found[0], "why"), BOTH);
}

#[test]
fn a_loop_with_no_failure_of_its_tool_behind_it_is_a_case_of_its_own() {
    let found = cases(vec![
        failed("1", "Read", "no such file", ""),
        failed("2", "Edit", "blocked by the retry guardrail: again", ""),
        failed("3", "Read", "blocked by the cycle guardrail: again", ""),
    ]);
    assert_eq!(found.len(), 3);
}

#[test]
fn a_guardrail_is_never_blamed_on_a_failure_that_is_not_right_behind_it() {
    let guard = "blocked by the failures guardrail: the last 5 calls all failed";
    let between = cases(vec![
        failed("1", "Read", "no such file", ""),
        failed("2", "Edit", "not found", ""),
        failed("3", "Read", guard, ""),
    ]);
    assert_eq!(between.len(), 3);
    let tests = r#","tests":{"ok":false}"#;
    let hidden = cases(vec![
        failed("1", "Read", "no such file", ""),
        failed("2", "Bash", "test a ... FAILED", tests),
        failed("3", "Read", guard, ""),
    ]);
    assert_eq!(hidden.len(), 2);
    let exits = r#","exit":1,"input":{"command":"make"}"#;
    let command = cases(vec![
        failed("1", "Bash", "the command timed out", ""),
        failed("2", "Bash", "Exit code 1\nbroken", exits),
        failed("3", "Bash", "blocked by the retry guardrail: again", ""),
    ]);
    assert_eq!(whole(&command[0], "times"), Some(1));
    assert_eq!(command.len(), 3);
}

fn open(card: &str) -> Value {
    let mut case = cases(vec![failed("1", "Edit", "not found", "")]).remove(0);
    set(&mut case, CARD, string(card));
    case
}

#[test]
fn a_case_that_never_came_back_after_a_new_opening_is_over_in_three_days() {
    let later = NOW + DAYS;
    assert!(quiet(&open(""), None, (later, NOW + 1)));
    assert!(!quiet(&open(""), None, (later - 1, NOW + 1)));
    assert!(!quiet(&open(""), None, (later, NOW)));
    let at = |fields: &str| quiet(&open("c"), Some(&card(fields)), (later, NOW + 1));
    let said = r##""items":[{"kind":"result","text":"# It was right\n\nThe call was wrong.\n\nNothing has to change."}]"##;
    assert!(at(&format!(
        r#"{{"state":"idle","column":"working",{said}}}"#
    )));
    assert!(!at(r#"{"state":"idle","column":"working"}"#));
    assert!(!at(r#"{"state":"waiting","column":"working"}"#));
    assert!(!at(r#"{"state":"idle","column":"review"}"#));
    assert!(!at(r#"{"state":"running","column":"working"}"#));
}

#[test]
fn a_case_closed_for_being_quiet_opens_again_the_first_time_it_comes_back() {
    let mut held = Held {
        cases: vec![open("")],
        ..Held::default()
    };
    let later = NOW + DAYS;
    held.reads(&[], (later, NOW + 1));
    assert_eq!(text(&held.cases[0], "state"), "solved");
    assert_eq!(whole(&held.cases[0], CLOSED), Some(NOW as i64));
    let mut item = failed("9", "Edit", "not found", "");
    set(&mut item, "at", figure(later));
    let mut back = holding(vec![item]);
    back.set("updatedAt", figure(later));
    held.reads(&[back], (later + 2, later + 1));
    assert_eq!(text(&held.cases[0], "state"), "open");
}

#[test]
fn only_what_asks_something_of_a_person_holds_a_place_of_the_engineer() {
    let made = |id: &str, state: &str, column: &str| {
        let fields = vec![("state", string(state)), ("column", string(column))];
        Card::blank(id, fields)
    };
    let from = holding(vec![failed("1", "Read", "no such file", "")]);
    let full = |state: &str, column: &str| {
        let ids = ["a", "b", "c"];
        let mut cards: Vec<Card> = ids.map(|id| made(id, state, column)).to_vec();
        cards.push(from.clone());
        let held = Held {
            cases: ids.map(open).to_vec(),
            ..Held::default()
        };
        held.full(&cards, NOW)
    };
    assert!(!full("idle", "working"));
    assert!(full("idle", "review") && full("waiting", "working") && full("failed", "working"));
    assert!(!needs(&made("a", "idle", "working")));
}

#[test]
fn the_engineer_s_task_knows_its_source_and_no_task_of_another_squad() {
    let folder = Scratch::new("engineer-source");
    let board = opened(&folder);
    let from = fails(&board, "Edit", "not found");
    let other = fails(&board, "Read", "no such file");
    let paused = crate::machine::now();
    board
        .flow
        .store
        .change(&other, |card| card.say("project", "elsewhere"));
    board.engineers(paused);
    let made = own(&board).remove(0);
    let (yes, no) = match made.text("description").contains("not found") {
        true => (from.clone(), other.clone()),
        false => (other.clone(), from.clone()),
    };
    assert!(source(&board, &made, &yes) && !source(&board, &made, &no));
    let person = board.flow.store.get(&yes).unwrap();
    assert!(!source(&board, &person, &yes));
    board
        .flow
        .store
        .change(&yes, |card| card.say("project", "moved"));
    assert!(!source(&board, &made, &yes));
    board.stop();
}
