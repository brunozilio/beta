use super::*;
use crate::card::item;

fn result(session: &str, (input, output, cost): (f64, f64, f64), took: f64) -> Value {
    let usage = object(vec![
        ("input", Value::Number(input)),
        ("output", Value::Number(output)),
        ("cost", Value::Number(cost)),
    ]);
    object(vec![
        ("type", string("result")),
        ("session", string(session)),
        ("usage", usage),
        ("duration_ms", Value::Number(took)),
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
    assert!(kept(&mut card, &result("s1", (100.0, 10.0, 0.5), 60_000.0)));
    kept(&mut card, &result("s1", (300.0, 30.0, 1.5), 120_000.0));
    assert_eq!(spent_of(&card, "input"), 300.0);
    assert_eq!(spent_of(&card, "output"), 30.0);
    assert_eq!(spent_of(&card, "cost"), 1.5);
    assert_eq!(spent_of(&card, "worked"), 180_000.0);
}

#[test]
fn a_new_conversation_adds_to_what_the_earlier_ones_spent() {
    let mut card = Card::blank("a", Vec::new());
    kept(&mut card, &result("s1", (100.0, 10.0, 0.5), 1000.0));
    kept(&mut card, &result("s2", (50.0, 5.0, 0.25), 1000.0));
    assert_eq!(spent_of(&card, "input"), 150.0);
    assert_eq!(spent_of(&card, "cost"), 0.75);
}

#[test]
fn many_conversations_fold_the_oldest_without_losing_what_they_spent() {
    let mut card = Card::blank("a", Vec::new());
    for at in 0..(SESSIONS + 5) {
        kept(&mut card, &result(&format!("s{at}"), (10.0, 1.0, 0.0), 0.0));
    }
    let sessions = list(card.0.get("spent").unwrap(), "sessions").len();
    assert_eq!(sessions, SESSIONS);
    assert_eq!(spent_of(&card, "input"), 10.0 * (SESSIONS + 5) as f64);
}

#[test]
fn a_figure_that_is_not_a_plain_positive_number_counts_as_nothing() {
    let mut card = Card::blank("a", Vec::new());
    kept(&mut card, &result("s1", (-5.0, f64::NAN, 1.0), -10.0));
    assert_eq!(spent_of(&card, "input"), 0.0);
    assert_eq!(spent_of(&card, "output"), 0.0);
    assert_eq!(spent_of(&card, "worked"), 0.0);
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
