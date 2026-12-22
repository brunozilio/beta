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
fn the_last_test_run_is_kept_with_its_counts() {
    let mut card = Card::blank("a", Vec::new());
    ran(&mut card, "cargo test", "done");
    assert!(kept(
        &mut card,
        &finished("test result: ok. 12 passed; 0 failed", true)
    ));
    ran(&mut card, "cargo test -p payments", "failed");
    kept(
        &mut card,
        &finished("test result: FAILED. 39 passed; 2 failed", false),
    );
    let tests = card.0.get("tests").unwrap();
    assert_eq!(tests.get("passed").and_then(Value::as_f64), Some(39.0));
    assert_eq!(tests.get("failed").and_then(Value::as_f64), Some(2.0));
    assert_eq!(text(tests, "command"), "cargo test -p payments");
    assert_eq!(card.items().last().unwrap().get("tests"), Some(tests));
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
