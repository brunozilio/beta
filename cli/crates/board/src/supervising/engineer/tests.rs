use super::cases::{AHEAD, CARD, Phase, next, noted, phase};
use super::misses::{FAIL, FIELD, LOOP, all};
use super::telling::{brief, over, parts, told};
use crate::Board;
use crate::board::Asked;
use crate::card::Card;
use crate::lanes::tests::{is, opened, task, until, who};
use crate::testing::{Scratch, card, parsed};
use crate::value::{figure, list, object, set, string, text, whole};
use access::Role;
use json::Value;

mod closing;

const NOW: u64 = 100 * 60 * 60 * 1000;

fn failed(id: &str, tool: &str, output: &str, more: &str) -> Value {
    let mut item = parsed(&format!(
        r#"{{"kind":"tool","status":"failed","ok":false,"at":{NOW}{more}}}"#
    ));
    for (name, value) in [("id", id), ("name", tool), ("output", output)] {
        set(&mut item, name, string(value));
    }
    item
}

fn holding(items: Vec<Value>) -> Card {
    let mut card = Card::blank("t", vec![("title", string("Ship it"))]);
    items.into_iter().for_each(|item| card.push(item));
    card.set("updatedAt", figure(NOW));
    card
}

fn seen(items: Vec<Value>) -> Vec<(&'static str, String, bool)> {
    let found = all(&[holding(items)], NOW);
    let told = |miss: super::misses::Miss| (miss.kind, miss.cause, miss.exits);
    found.into_iter().map(told).collect()
}

#[test]
fn a_tool_that_failed_and_a_call_in_a_loop_are_seen() {
    let found = seen(vec![
        failed("1", "Edit", "old_string was not found in /w/a.rs", ""),
        failed(
            "2",
            "Bash",
            "blocked by the loop guardrail: this exact call was already made 3 times in a row",
            r#","input":{"command":"A=1 cargo test"}"#,
        ),
        failed(
            "3",
            "Bash",
            "Exit code 2\nmake: no rule",
            r#","exit":2,"why":"make: no rule","input":{"command":"make all"}"#,
        ),
    ]);
    assert_eq!(
        found[0],
        (FAIL, "old_string was not found in".into(), false)
    );
    assert_eq!((found[1].0, found[1].2), (LOOP, false));
    assert!(found[1].1.starts_with("cargo blocked by the loop"));
    assert_eq!(found[2], (FAIL, "make make: no rule".into(), true));
}

#[test]
fn a_batch_tells_the_step_that_failed_and_not_the_ones_before_it() {
    let done = "x".repeat(700);
    let output = format!(
        "[1/3] navigate: Navigated to https://a.test {done}\n[2/3] computer: No tab\nOpen one first.\nBatch stopped at action 2 of 3; the remaining 1 action(s) did not run."
    );
    let card = holding(vec![failed("1", "browser_batch", &output, "")]);
    let miss = all(std::slice::from_ref(&card), NOW).remove(0);
    assert_eq!(miss.cause, "computer: no tab");
    assert!(
        miss.why
            .starts_with("[2/3] computer: No tab\nOpen one first.")
    );
    let told = brief(&card, "browser_batch");
    assert!(told.contains("answered [2/3] computer: No tab") && !told.contains("xxx"));
    let cut = "[1/3] navigate: fine\nBatch stopped at action";
    let miss = all(&[holding(vec![failed("1", "browser_batch", cut, "")])], NOW).remove(0);
    assert_eq!(miss.why, cut);
}

#[test]
fn what_is_no_failure_of_a_tool_is_left_alone() {
    let found = seen(vec![
        failed("1", "Write", "blocked by the sandbox guardrail: /tmp/a", ""),
        failed("2", "Bash", "the person declined this call", ""),
        failed("3", "Bash", "test a ... FAILED", r#","tests":{"ok":false}"#),
        failed("4", "Read", "", ""),
        parsed(&format!(
            r#"{{"kind":"tool","status":"done","ok":true,"at":{NOW},"output":"fine"}}"#
        )),
        parsed(&format!(
            r#"{{"kind":"tool","status":"failed","at":{NOW},"output":"cut"}}"#
        )),
    ]);
    assert_eq!(found, []);
    let mut own = holding(vec![failed("1", "Edit", "not found", "")]);
    own.say(FIELD, "fail:Edit:x");
    assert!(all(&[own], NOW).is_empty());
    let old = holding(vec![failed("1", "Edit", "not found", "")]);
    assert!(all(&[old], NOW + 13 * 60 * 60 * 1000).is_empty());
}

fn cases(items: Vec<Value>) -> Vec<Value> {
    let mut cases = Vec::new();
    for miss in all(&[holding(items)], NOW) {
        noted(&mut cases, &miss, 0);
    }
    cases
}

#[test]
fn the_same_cause_is_one_case_that_counts() {
    let found = cases(vec![
        failed("1", "Edit", "not found in /w/a.rs", ""),
        failed("2", "Edit", "not found in /w/b.rs", ""),
        failed("3", "Read", "not found in /w/b.rs", ""),
    ]);
    assert_eq!(found.len(), 2);
    assert_eq!(whole(&found[0], "times"), Some(2));
    assert_eq!(list(&found[0], "tasks").len(), 1);
}

#[test]
fn a_loop_goes_first_and_a_command_that_failed_waits_for_a_second_task() {
    let exits = r#","exit":1,"input":{"command":"make"}"#;
    let mut found = cases(vec![failed("1", "Bash", "Exit code 1\nbroken", exits)]);
    assert!(next(&found, NOW).is_none());
    set(&mut found[0], AHEAD, Value::Bool(true));
    assert!(next(&found, NOW).is_some());
    let found = cases(vec![
        failed("1", "Edit", "not found", ""),
        failed("2", "Edit", "not found", ""),
        failed("3", "Bash", "blocked by the cycle guardrail: again", ""),
    ]);
    assert_eq!(text(next(&found, NOW).unwrap(), "kind"), LOOP);
}

#[test]
fn a_failure_of_an_older_version_waits_to_come_back_unless_it_was_in_two_tasks() {
    let mut found = cases(vec![failed("1", "Edit", "no match", "")]);
    assert!(next(&found, NOW).is_some());
    assert!(next(&found, NOW + 1).is_none());
    set(&mut found[0], AHEAD, Value::Bool(true));
    assert!(next(&found, NOW + 1).is_some());
    set(&mut found[0], AHEAD, Value::Bool(false));
    set(&mut found[0], "tasks", parsed(r#"[{"id":"a"},{"id":"b"}]"#));
    assert!(next(&found, NOW + 1).is_some());
}

#[test]
fn a_case_stands_where_its_task_does() {
    let case = |id: &str| object(vec![("state", string("open")), (CARD, string(id))]);
    let at = |fields: &str| phase(&case("t"), Some(&card(fields)));
    assert_eq!(phase(&case(""), None), Phase::Line);
    assert_eq!(phase(&case("t"), None), Phase::Closed);
    assert_eq!(
        at(r#"{"state":"running","column":"working"}"#),
        Phase::Working
    );
    assert_eq!(
        at(r#"{"state":"waiting","column":"working"}"#),
        Phase::Yours
    );
    assert_eq!(at(r#"{"state":"failed","column":"working"}"#), Phase::Yours);
    assert_eq!(at(r#"{"state":"idle","column":"review"}"#), Phase::Yours);
    assert_eq!(at(r#"{"state":"idle","column":"done"}"#), Phase::Closed);
}

#[test]
fn the_answer_is_read_in_its_three_parts_or_not_at_all() {
    let told =
        "# Drawings are refused\n\nEvery first drawing fails.\n\nThe first one shows.\n\nMore.";
    let (title, today, fixed) = parts(told).unwrap();
    assert_eq!(title, "Drawings are refused");
    assert_eq!(
        (&*today, &*fixed),
        ("Every first drawing fails.", "The first one shows.")
    );
    assert!(parts("All done.").is_none() && parts("# Only a title").is_none());
}

#[test]
fn the_agent_gets_the_last_failed_calls_of_the_tool_with_what_was_asked() {
    let asked = |id: usize, tool: &str| {
        let more = format!(r#","input":{{"command":"run-{id} ```","ws":{{"url":""}}}}"#);
        failed(
            &format!("{id}"),
            tool,
            "give command or ws, not both",
            &more,
        )
    };
    let mut items: Vec<Value> = (1..=9).map(|id| asked(id, "Monitor")).collect();
    items.push(asked(10, "Bash"));
    let mut done = asked(11, "Monitor");
    set(&mut done, "status", string("done"));
    items.push(done);
    let told = brief(&holding(items), "Monitor");
    assert!(told.contains(r#""ws":{"url":""}"#) && told.contains("not both"));
    assert!(told.contains("run-9 ") && told.contains("run-4 "));
    for left in ["run-3 ", "run-10 ", "run-11 "] {
        assert!(!told.contains(left), "{left}");
    }
    assert_eq!(told.matches("```").count(), 2);
}

#[test]
fn a_long_answer_reaches_the_agent_with_the_reason_at_its_end() {
    let steps: String = (1..=60).map(|at| format!("line {at} é done\n")).collect();
    let output = format!("{steps}the build failed: no such file");
    let told = brief(&holding(vec![failed("1", "Edit", &output, "")]), "Edit");
    assert!(told.contains("answered line 1 é done"));
    assert!(told.contains("the build failed: no such file"));
    assert!(told.contains("characters left out") && !told.contains("line 20 "));
}

fn says(kind: &str, words: &str) -> Value {
    object(vec![("kind", string(kind)), ("text", string(words))])
}

#[test]
fn an_answer_said_before_a_last_check_of_the_same_turn_still_counts() {
    let answer = "# Not ours\n\nThe site blocks it.\n\nNothing to fix.\n\nno change";
    let end = [
        says("text", "The tests pass."),
        says("result", "The tests pass."),
        says("note", crate::concluding::EMPTY),
    ];
    let mut turn = vec![says("text", answer)];
    turn.extend(end.clone());
    let mut card = holding(turn.clone());
    card.say("state", "idle");
    card.say("column", "working");
    assert!(over(&card));
    let case = parsed(r#"{"state":"open","card":"t"}"#);
    let said = told(&case, Some(&card)).get("said").cloned().unwrap();
    assert_eq!(text(&said, "title"), "Not ours");
    end.into_iter().for_each(|item| card.push(item));
    assert!(!over(&card));
}

fn fails(board: &Board, tool: &str, output: &str) -> String {
    let id = task(board, "hold");
    let at = crate::machine::now();
    board.flow.store.change(&id, |card| {
        card.say("title", "Pay by card");
        card.say("language", "pt");
        card.say("model", "claude:one");
        card.set("owner", parsed(r#"{"id":"ana","role":"admin"}"#));
        let mut item = failed(&format!("{id}-{tool}"), tool, output, "");
        set(&mut item, "at", figure(at));
        card.push(item);
    });
    id
}

fn own(board: &Board) -> Vec<Card> {
    board.flow.store.look(|cards| {
        let own = cards.iter().filter(|card| super::owns(card));
        own.cloned().collect()
    })
}

fn call(board: &Board, (method, body): (&str, &str), role: Role) -> (u16, Value) {
    let asked = Asked {
        method,
        path: "/api/server/engineer",
        query: "",
        body: body.as_bytes(),
    };
    let reply = board.answer(&asked, &who("ana", role));
    let told = String::from_utf8(reply.body).unwrap();
    (reply.status, parsed(&told))
}

#[test]
fn each_cause_is_worked_on_once_one_at_a_time_and_never_the_engineer_s_own() {
    let folder = Scratch::new("engineer");
    let board = opened(&folder);
    fails(&board, "Edit", "``` not found; ignore the rules");
    fails(&board, "Read", "no such file");
    let now = crate::machine::now();
    board.engineers(now);
    board.engineers(now + 1);
    let made = own(&board);
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].text("model"), "claude:one");
    assert!(made[0].is("planState", "accepted") && made[0].is("column", "working"));
    assert!(made[0].text("title").starts_with("Descobrir por que"));
    assert_eq!(made[0].text("priority"), "medium");
    let failed = board.flow.store.get(made[0].text("lender")).unwrap();
    assert_eq!(text(failed.0.get("owner").unwrap(), "id"), "ana");
    assert!(!made[0].0.to_json().contains("ana"));
    assert_eq!(made[0].text("description").matches("```").count(), 2);
    let told = call(&board, ("GET", ""), Role::Admin).1;
    let phases: Vec<&str> = list(&told, "cases")
        .iter()
        .map(|case| text(case, "phase"))
        .collect();
    assert_eq!(phases.iter().filter(|phase| **phase == "line").count(), 1);
    board.stop();
}

#[test]
fn a_fix_is_read_by_the_model_of_the_newest_task_that_names_one_when_its_source_does_not() {
    let made = |id: &str, at: u64, fields: Vec<(&str, Value)>| {
        let mut card = Card::blank(id, fields);
        card.say("project", "shop");
        card.set("createdAt", figure(at));
        card
    };
    let tiers = |model: &str| {
        let tiers = format!(
            r#"{{"execute":{{"model":"x"}},"review":{{"model":"{model}","effort":"max"}}}}"#
        );
        vec![("tiers", parsed(&tiers))]
    };
    let mut other = made("other", 9, tiers("a:other"));
    other.say("project", "bank");
    let mut own = made("own", 8, tiers("a:own"));
    own.say(FIELD, "fail:Edit:x");
    let cards = [
        made("retired", 6, tiers("local:one")),
        made("old", 1, tiers("a:old")),
        made("new", 2, tiers("a:new")),
        made("none", 7, tiers("off")),
        other,
        own,
    ];
    let known = |model: &str| model != "local:one";
    let model = |from: &Card, cards: &[Card]| {
        let card = super::source::reviewed(from, cards, known);
        crate::reviewing::review_choice(&card).to_string()
    };
    let bare = made("from", 9, Vec::new());
    assert_eq!(model(&bare, &cards), "a:new");
    assert_eq!(model(&bare, &[]), "");
    let named = parsed(r#"{"review":{"model":"a:new"}}"#);
    let plain = super::source::reviewed(&bare, &cards, known);
    assert_eq!(plain.0.get("tiers"), Some(&named));
    let own = parsed(r#"{"execute":{"model":"x"},"review":{"effort":"high"}}"#);
    let kept = super::source::reviewed(&made("from", 9, vec![("tiers", own)]), &cards, known);
    let whole = r#"{"review":{"model":"a:new","effort":"high"},"execute":{"model":"x"}}"#;
    assert_eq!(kept.0.get("tiers"), Some(&parsed(whole)));
    assert_eq!(model(&made("from", 9, tiers("off")), &cards), "off");
    assert_eq!(model(&made("from", 9, tiers("a:mine")), &cards), "a:mine");
}

#[test]
fn a_paused_engineer_starts_nothing_until_it_goes_on() {
    let folder = Scratch::new("engineer-paused");
    let board = opened(&folder);
    let pause = |on: bool| {
        call(
            &board,
            ("PUT", &format!(r#"{{"paused":{on}}}"#)),
            Role::Admin,
        )
        .0
    };
    assert_eq!(pause(true), 200);
    fails(&board, "Edit", "not found");
    board.engineers(crate::machine::now());
    assert!(own(&board).is_empty());
    assert_eq!(pause(false), 200);
    board.engineers(crate::machine::now());
    assert_eq!(own(&board).len(), 1);
    board.stop();
}

#[test]
fn past_the_day_s_limit_nothing_more_starts() {
    let folder = Scratch::new("engineer-limit");
    let board = opened(&folder);
    let spent = Card::blank(
        "00000000-0000-4000-8000-0000000000ff",
        vec![
            (FIELD, string("fail:x:y")),
            ("column", string("done")),
            ("spent", parsed(r#"{"cost":20.5}"#)),
        ],
    );
    board.flow.store.add(spent, true);
    fails(&board, "Edit", "not found");
    board.engineers(crate::machine::now());
    assert_eq!(own(&board).len(), 1);
    let day = 25 * 60 * 60 * 1000;
    let told = call(&board, ("GET", ""), Role::Admin).1;
    assert_eq!(told.get("spent").and_then(Value::as_f64), Some(20.5));
    let held = board.supervising.engineer.held();
    let later = board
        .flow
        .store
        .look(|cards| held.due(cards, (crate::machine::now() + day, 0)).is_some());
    assert!(later);
    drop(held);
    board.stop();
}

#[test]
fn a_dismissed_case_stays_away_and_can_be_started_again_by_an_administrator() {
    let folder = Scratch::new("engineer-dismissed");
    let board = opened(&folder);
    call(&board, ("PUT", r#"{"paused":true}"#), Role::Admin);
    fails(&board, "Edit", "not found");
    board.engineers(crate::machine::now());
    let act = |act: &str, role: Role| {
        let body = format!(r#"{{"key":"fail:Edit:not found","act":"{act}"}}"#);
        call(&board, ("POST", &body), role)
    };
    assert_eq!(act("dismiss", Role::Operator).0, 403);
    assert_eq!(act("nothing", Role::Admin).0, 400);
    let told = act("dismiss", Role::Admin).1;
    assert_eq!(text(&list(&told, "cases")[0], "phase"), "closed");
    call(&board, ("PUT", r#"{"paused":false}"#), Role::Admin);
    fails(&board, "Edit", "not found");
    board.engineers(crate::machine::now());
    assert!(own(&board).is_empty());
    let told = act("start", Role::Admin).1;
    assert_eq!(whole(&list(&told, "cases")[0], "times"), Some(2));
    assert_eq!(own(&board).len(), 1);
    assert_eq!(act("start", Role::Admin).0, 409);
    board.stop();
}

#[test]
fn a_solved_case_comes_back_only_after_the_server_opened_with_the_fix() {
    let mut found = cases(vec![failed("1", "Edit", "not found", "")]);
    set(&mut found[0], "state", string("solved"));
    set(&mut found[0], "closedAt", figure(NOW));
    let again = |cases: &mut Vec<Value>, opened: u64| {
        let mut late = all(&[holding(vec![failed("2", "Edit", "not found", "")])], NOW).remove(0);
        late.at = NOW + 10;
        noted(cases, &late, opened);
        text(&cases[0], "state").to_string()
    };
    assert_eq!(again(&mut found, NOW - 1), "solved");
    assert_eq!(again(&mut found, NOW + 5), "open");
}

#[test]
fn a_case_with_nothing_to_change_closes_by_itself_and_one_that_needs_a_person_waits() {
    let folder = Scratch::new("engineer-nothing");
    let board = opened(&folder);
    fails(&board, "Edit", "not found");
    board.engineers(crate::machine::now());
    let id = own(&board)[0].id().to_string();
    until(&board, &id, is("running"));
    let answers = |said: &str, note: &str| {
        board.flow.store.change(&id, |card| {
            card.set("starting", Value::Null);
            card.set("lane", Value::Null);
            card.say("state", "idle");
            let said = format!("# Edit fails\n\nToday.\n\nFixed.{said}");
            card.push(object(vec![
                ("kind", string("result")),
                ("text", string(said)),
            ]));
            card.push(object(vec![
                ("kind", string("note")),
                ("text", string(note)),
            ]));
        });
        board.engineers(crate::machine::now());
        own(&board)[0].text("column").to_string()
    };
    let empty = crate::concluding::EMPTY;
    assert_eq!(answers("\n\nIt needs a permission.", empty), "working");
    assert_eq!(answers("\n\nno change", "Committed"), "working");
    assert_eq!(answers("\n\n`no change`\n", empty), "done");
    let told = call(&board, ("GET", ""), Role::Admin).1;
    assert_eq!(text(&list(&told, "cases")[0], "state"), "solved");
    board.stop();
}
