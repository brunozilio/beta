use super::*;
use crate::card::item;

fn result(session: &str, (input, output, cost): (f64, f64, f64)) -> Value {
    let usage = object(vec![
        ("input", Value::Number(input)),
        ("output", Value::Number(output)),
        ("cost", Value::Number(cost)),
    ]);
    object(vec![
        ("type", string("result")),
        ("session", string(session)),
        ("usage", usage),
    ])
}

fn spent_of(card: &Card, name: &str) -> f64 {
    card.0
        .get("spent")
        .and_then(|spent| spent.get(name))
        .and_then(Value::as_f64)
        .unwrap()
}

fn ran(card: &mut Card, command: &str, status: &str) {
    let input = object(vec![("command", string(command))]);
    let fields = vec![
        ("name", string("Bash")),
        ("input", input),
        ("status", string(status)),
    ];
    card.push(item("tool", fields));
}

fn finished(output: &str, ok: bool) -> Value {
    object(vec![
        ("type", string("tool_result")),
        ("name", string("Bash")),
        ("ok", Value::Bool(ok)),
        ("text", string(output)),
    ])
}

#[test]
fn a_session_s_totals_count_once_however_many_turns_it_reports() {
    let mut card = Card::blank("a", Vec::new());
    assert!(kept(&mut card, &result("s1", (100.0, 10.0, 0.5))));
    kept(&mut card, &result("s1", (300.0, 30.0, 1.5)));
    assert_eq!(spent_of(&card, "input"), 300.0);
    assert_eq!(spent_of(&card, "output"), 30.0);
    assert_eq!(spent_of(&card, "cost"), 1.5);
}

#[test]
fn the_tests_of_a_background_command_are_counted_when_its_last_output_is_read() {
    let mut card = Card::blank("a", Vec::new());
    let tool = |name: &str, given: (&str, &str), output: &str| {
        let fields = vec![
            ("name", string(name)),
            ("input", object(vec![(given.0, string(given.1))])),
            ("output", string(output)),
            ("status", string("done")),
        ];
        item("tool", fields)
    };
    let started = "Started bg_1 in the background. Read its output with TaskOutput.";
    card.push(tool("Bash", ("command", "cargo test"), started));
    let event = object(vec![
        ("type", string("tool_result")),
        ("name", string("TaskOutput")),
    ]);
    let poll = |output: &str| tool("TaskOutput", ("task_id", "bg_1"), output);
    card.push(poll("running\ntest result: ok. 2 passed; 0 failed"));
    assert!(!kept(&mut card, &event));
    card.push(poll(
        "exited with status 101\ntest result: FAILED. 1 passed; 1 failed",
    ));
    assert!(kept(&mut card, &event));
    let tests = card.items().last().unwrap().get("tests").unwrap();
    assert_eq!(counted(tests, "passed"), 3.0);
    assert_eq!(counted(tests, "failed"), 1.0);
    assert_eq!(card.0.get("tests"), Some(tests));
}

#[test]
fn a_new_conversation_adds_to_what_the_earlier_ones_spent() {
    let mut card = Card::blank("a", Vec::new());
    kept(&mut card, &result("s1", (100.0, 10.0, 0.5)));
    kept(&mut card, &result("s2", (50.0, 5.0, 0.25)));
    assert_eq!(spent_of(&card, "input"), 150.0);
    assert_eq!(spent_of(&card, "cost"), 0.75);
}

#[test]
fn many_conversations_fold_the_oldest_without_losing_what_they_spent() {
    let mut card = Card::blank("a", Vec::new());
    for at in 0..(SESSIONS + 5) {
        kept(&mut card, &result(&format!("s{at}"), (10.0, 1.0, 0.0)));
    }
    let sessions = list(card.0.get("spent").unwrap(), "sessions").len();
    assert_eq!(sessions, SESSIONS);
    assert_eq!(spent_of(&card, "input"), 10.0 * (SESSIONS + 5) as f64);
}

#[test]
fn a_figure_that_is_not_a_plain_positive_number_counts_as_nothing() {
    let mut card = Card::blank("a", Vec::new());
    kept(&mut card, &result("s1", (-5.0, f64::NAN, 1.0)));
    assert_eq!(spent_of(&card, "input"), 0.0);
    assert_eq!(spent_of(&card, "output"), 0.0);
}

#[test]
fn the_widest_test_run_is_kept_and_a_narrower_one_stays_on_its_own_row() {
    let mut card = Card::blank("a", Vec::new());
    ran(&mut card, "cargo test", "done");
    assert!(kept(
        &mut card,
        &finished("test result: ok. 12 passed; 0 failed", true)
    ));
    ran(&mut card, "cargo test -p payments", "done");
    kept(
        &mut card,
        &finished("test result: ok. 3 passed; 0 failed", true),
    );
    let tests = card.0.get("tests").unwrap();
    assert_eq!(counted(tests, "passed"), 12.0);
    assert_eq!(text(tests, "command"), "cargo test");
    let last = card.items().last().unwrap().get("tests").unwrap();
    assert_eq!(counted(last, "passed"), 3.0);
    ran(&mut card, "cargo test", "failed");
    let again = finished("test result: FAILED. 11 passed; 1 failed", false);
    kept(&mut card, &again);
    assert_eq!(counted(card.0.get("tests").unwrap(), "failed"), 1.0);
}

#[test]
fn a_command_that_runs_no_tests_leaves_the_last_run_alone() {
    let mut card = Card::blank("a", Vec::new());
    ran(&mut card, "cargo test", "done");
    kept(
        &mut card,
        &finished("test result: ok. 12 passed; 0 failed", true),
    );
    ran(&mut card, "ls", "done");
    assert!(!kept(&mut card, &finished("3 passed.txt", true)));
    let tests = card.0.get("tests").unwrap();
    assert_eq!(tests.get("passed").and_then(Value::as_f64), Some(12.0));
}

#[test]
fn a_turn_s_calls_are_counted_as_they_end_and_its_result_settles_the_total() {
    let mut card = Card::blank("c", vec![]);
    let call = |session: &str, figures| {
        let mut event = result(session, figures);
        set(&mut event, "type", string("spent"));
        event
    };
    kept(&mut card, &result("title", (600.0, 20.0, 0.0)));
    card.say("state", "running");
    kept(&mut card, &call("one", (100.0, 10.0, 0.5)));
    kept(&mut card, &call("one", (200.0, 20.0, 0.25)));
    assert_eq!(spent_of(&card, "input"), 900.0);
    assert_eq!(spent_of(&card, "cost"), 0.75);
    let due = |card: &Card| {
        card.0
            .get("clock")
            .and_then(|clock| clock.get("due"))
            .is_some()
    };
    assert!(due(&card));
    kept(&mut card, &result("one", (310.0, 30.0, 0.8)));
    assert_eq!(spent_of(&card, "input"), 910.0);
    assert_eq!(spent_of(&card, "cost"), 0.8);
    assert!(!due(&card));
}

fn job(command: &str, tail: &str, exit: f64) -> Value {
    object(vec![
        ("id", string("bg_1")),
        ("command", string(command)),
        ("tail", string(tail)),
        ("exit", Value::Number(exit)),
    ])
}

#[test]
fn a_background_run_counts_when_it_ends_and_its_read_only_adds_the_number() {
    let mut card = Card::blank("a", Vec::new());
    ran(&mut card, "node --test test/a.test.js", "done");
    kept(&mut card, &finished("# pass 5\n# fail 0", true));
    let command = "make check > /tmp/a.log 2>&1; echo exit $?; tail -5 /tmp/a.log";
    apart(&mut card, &job(command, "exit 0\nfail 0", 0.0));
    let tests = card.0.get("tests").unwrap();
    assert_eq!(text(tests, "command"), "make check");
    assert_eq!(tests.get("ok"), Some(&Value::Bool(true)));
    assert_eq!(tests.get("passed"), None);
    apart(&mut card, &job("make check", "", -1.0));
    assert_eq!(
        card.0.get("tests").unwrap().get("ok"),
        Some(&Value::Bool(true))
    );
    apart(&mut card, &job("make check", "", 2.0));
    assert_eq!(
        card.0.get("tests").unwrap().get("ok"),
        Some(&Value::Bool(false))
    );
}

#[test]
fn a_card_told_the_wrong_run_is_read_again_from_what_it_kept() {
    let mut card = Card::blank("a", Vec::new());
    let run = |command: &str, output: &str| {
        let input = object(vec![("command", string(command))]);
        item(
            "tool",
            vec![
                ("name", string("Bash")),
                ("input", input),
                ("output", string(output)),
                ("status", string("done")),
            ],
        )
    };
    card.push(run("make test", "# pass 40\n# fail 0"));
    card.push(run(
        "cat > a.py <<'E'\ncheck\nE\nnode --test a.test.js",
        "# pass 5\n# fail 0",
    ));
    let wrong =
        [("passed", 5.0), ("failed", 0.0)].map(|(name, count)| (name, Value::Number(count)));
    card.set("tests", object(wrong.to_vec()));
    assert!(stale(&card));
    reread(&mut card);
    assert!(!stale(&card));
    assert_eq!(counted(card.0.get("tests").unwrap(), "passed"), 40.0);
    let last = card.items().last().unwrap().get("tests").unwrap();
    assert_eq!(text(last, "command"), "node --test a.test.js");
    let mut bare = Card::blank("b", vec![("tests", object(wrong.to_vec()))]);
    reread(&mut bare);
    assert_eq!(bare.0.get("tests"), Some(&Value::Null));
}

#[test]
fn a_resumed_session_tells_its_whole_figure_and_the_calls_after_it_add_up() {
    let mut card = Card::blank("a", Vec::new());
    let told = |figures, whole| {
        let mut event = result("s1", figures);
        set(&mut event, "type", string("spent"));
        set(&mut event, "whole", Value::Bool(whole));
        event
    };
    kept(&mut card, &told((900.0, 90.0, 2.0), true));
    kept(&mut card, &told((100.0, 10.0, 0.5), false));
    assert_eq!(spent_of(&card, "input"), 1000.0);
    assert_eq!(spent_of(&card, "cost"), 2.5);
}

#[test]
fn a_run_that_fails_after_a_wider_one_passed_is_shown_until_it_or_a_wider_one_passes() {
    let mut card = Card::blank("a", Vec::new());
    let mut told = |command: &str, output: &str, ok: bool| {
        ran(&mut card, command, if ok { "done" } else { "failed" });
        kept(&mut card, &finished(output, ok));
        let tests = card.0.get("tests").unwrap();
        let fine = tests.get("ok") == Some(&Value::Bool(true));
        (text(tests, "command").to_string(), fine)
    };
    let (good, bad) = (
        "test result: ok. 9 passed; 0 failed",
        "test result: FAILED. 1 passed; 1 failed",
    );
    let shown = |command: &str, fine: bool| (command.to_string(), fine);
    assert_eq!(told("make check", good, true), shown("make check", true));
    assert_eq!(
        told("cargo test -p pay", good, true),
        shown("make check", true)
    );
    assert_eq!(
        told("cargo test -p pay", bad, false),
        shown("cargo test -p pay", false)
    );
    assert_eq!(
        told("cargo test -p web", good, true),
        shown("cargo test -p pay", false)
    );
    assert_eq!(
        told("cargo test -p web", bad, false),
        shown("cargo test -p web", false)
    );
    assert_eq!(
        told("cargo test -p web", good, true),
        shown("cargo test -p pay", false)
    );
    assert_eq!(
        told("cargo test -p pay", good, true),
        shown("make check", true)
    );
    assert_eq!(
        told("cargo test -p pay", bad, false),
        shown("cargo test -p pay", false)
    );
    assert_eq!(told("cargo test", good, true), shown("make check", true));
    assert_eq!(told("make check", bad, false), shown("make check", false));
    assert_eq!(
        told("cargo test -p pay", good, true),
        shown("make check", false)
    );
    assert_eq!(told("make check", good, true), shown("make check", true));
}

fn told_of(card: &Card) -> (String, bool) {
    let tests = card.0.get("tests").unwrap();
    let fine = tests.get("ok") == Some(&Value::Bool(true));
    (text(tests, "command").to_string(), fine)
}

#[test]
fn another_tool_s_whole_run_does_not_answer_for_a_failure() {
    let mut card = Card::blank("a", Vec::new());
    ran(&mut card, "cargo test -p pay", "failed");
    kept(
        &mut card,
        &finished("test result: FAILED. 1 passed; 1 failed", false),
    );
    ran(&mut card, "npm test", "done");
    kept(&mut card, &finished("# pass 90\n# fail 0", true));
    assert_eq!(told_of(&card), ("cargo test -p pay".to_string(), false));
}

#[test]
fn reading_late_a_background_run_that_passed_does_not_clear_a_later_failure() {
    let mut card = Card::blank("a", Vec::new());
    let given = |name: &str, value: &str| object(vec![(name, string(value))]);
    let tool = |name: &str, input: Value, output: &str| {
        let fields = vec![
            ("name", string(name)),
            ("input", input),
            ("output", string(output)),
            ("status", string("done")),
        ];
        item("tool", fields)
    };
    let started = "Started bg_1 in the background. Read its output with TaskOutput.";
    card.push(tool("Bash", given("command", "make check"), started));
    apart(&mut card, &job("make check", "", 0.0));
    assert_eq!(told_of(&card), ("make check".to_string(), true));
    ran(&mut card, "cargo test -p pay", "failed");
    kept(
        &mut card,
        &finished("test result: FAILED. 1 passed; 1 failed", false),
    );
    let output = "exited with status 0\ntest result: ok. 9 passed; 0 failed";
    card.push(tool("TaskOutput", given("task_id", "bg_1"), output));
    let read = object(vec![
        ("type", string("tool_result")),
        ("name", string("TaskOutput")),
    ]);
    kept(&mut card, &read);
    assert_eq!(told_of(&card), ("cargo test -p pay".to_string(), false));
    ran(&mut card, "cargo test -p pay", "done");
    kept(
        &mut card,
        &finished("test result: ok. 2 passed; 0 failed", true),
    );
    assert_eq!(told_of(&card), ("make check".to_string(), true));
    assert_eq!(counted(card.0.get("tests").unwrap(), "passed"), 9.0);
}

#[test]
fn a_card_from_before_failures_were_followed_is_read_again_in_the_order_things_ended() {
    let mut card = Card::blank("a", Vec::new());
    let run = |command: &str, (output, status): (&str, &str), at: f64| {
        let fields = vec![
            ("name", string("Bash")),
            ("input", object(vec![("command", string(command))])),
            ("output", string(output)),
            ("status", string(status)),
        ];
        let mut made = item("tool", fields);
        set(&mut made, "at", Value::Number(at));
        made
    };
    card.push(run(
        "cargo test -p pay",
        ("test result: FAILED. 0 passed; 1 failed", "failed"),
        10.0,
    ));
    let mut check = job("make check", "", 0.0);
    set(&mut check, "ended", Value::Number(20.0));
    card.set("jobs", Value::Array(vec![check]));
    let before = tested::outcome("make check", ("", true), true).unwrap();
    card.set("tests", before);
    assert!(stale(&card));
    reread(&mut card);
    assert_eq!(told_of(&card), ("make check".to_string(), true));
    card.push(run(
        "cargo test -p pay",
        ("test result: FAILED. 0 passed; 1 failed", "failed"),
        30.0,
    ));
    card.set("ran", Value::Null);
    reread(&mut card);
    assert_eq!(told_of(&card), ("cargo test -p pay".to_string(), false));
    assert!(!stale(&card));
}

fn cached(
    kind: &str,
    session: &str,
    (input, read, write): (f64, f64, f64),
    cost: Option<f64>,
) -> Value {
    let count = Value::Number;
    let mut usage = vec![
        ("input", count(input)),
        ("cache_read", count(read)),
        ("cache_write", count(write)),
        ("output", count(10.0)),
        ("priced", Value::Bool(cost.is_some())),
    ];
    usage.extend(cost.map(|cost| ("cost", count(cost))));
    object(vec![
        ("type", string(kind)),
        ("session", string(session)),
        ("usage", object(usage)),
    ])
}

#[test]
fn what_was_read_from_and_written_to_the_cache_is_input_in_every_way_it_is_told() {
    let mut card = Card::blank("a", Vec::new());
    kept(
        &mut card,
        &cached("result", "title", (600.0, 0.0, 0.0), Some(0.25)),
    );
    kept(
        &mut card,
        &cached("spent", "own", (3.0, 900.0, 97.0), Some(0.5)),
    );
    kept(
        &mut card,
        &cached("spent", "own", (2.0, 990.0, 8.0), Some(0.5)),
    );
    assert_eq!(spent_of(&card, "input"), 2600.0);
    assert_eq!(spent_of(&card, "cost"), 1.25);
    kept(
        &mut card,
        &cached("result", "own", (5.0, 1890.0, 105.0), Some(1.0)),
    );
    assert_eq!(spent_of(&card, "input"), 2600.0);
    let sessions = list(card.0.get("spent").unwrap(), "sessions");
    assert!(
        sessions
            .iter()
            .all(|each| each.get("full") == Some(&Value::Bool(true)))
    );
}

#[test]
fn a_cost_nobody_knows_is_none_and_makes_the_total_none() {
    let mut card = Card::blank("a", Vec::new());
    kept(
        &mut card,
        &cached("result", "title", (600.0, 0.0, 0.0), Some(0.25)),
    );
    kept(&mut card, &cached("spent", "own", (3.0, 900.0, 0.0), None));
    kept(
        &mut card,
        &cached("spent", "own", (3.0, 900.0, 0.0), Some(0.5)),
    );
    let cost = |card: &Card| {
        card.0
            .get("spent")
            .and_then(|spent| spent.get("cost"))
            .cloned()
    };
    assert_eq!(cost(&card), Some(Value::Null));
    kept(
        &mut card,
        &cached("result", "own", (6.0, 1800.0, 0.0), Some(1.0)),
    );
    assert_eq!(cost(&card), Some(Value::Number(1.25)));
}
