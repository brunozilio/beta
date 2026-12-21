use super::*;
use crate::value::text;

fn of(output: &str) -> (Option<u64>, Option<u64>) {
    let counted = counted(output).unwrap();
    (counted.passed, counted.failed)
}

#[test]
fn cargo_sums_the_result_line_of_every_crate() {
    let output = "running 3 tests\ntest result: ok. 3 passed; 0 failed; 0 ignored\n\nrunning 41 tests\ntest result: FAILED. 38 passed; 3 failed; 0 ignored";
    assert_eq!(of(output), (Some(41), Some(3)));
}

#[test]
fn jest_reads_the_tests_line_and_not_the_suites_line() {
    let output = "Test Suites: 1 failed, 3 passed, 4 total\nTests:       2 failed, 41 passed, 43 total\nSnapshots:   0 total\nTime:        2.1 s";
    assert_eq!(of(output), (Some(41), Some(2)));
}

#[test]
fn vitest_pytest_and_node_say_their_counts_their_own_way() {
    assert_eq!(
        of(" Test Files  2 passed (2)\n      Tests  1 failed | 40 passed (41)\n   Duration  1s"),
        (Some(40), Some(1))
    );
    assert_eq!(
        of("===== 198 passed, 2 failed in 4.1s ====="),
        (Some(198), Some(2))
    );
    assert_eq!(of("# tests 12\n# pass 12\n# fail 0"), (Some(12), Some(0)));
    assert_eq!(of("  41 passing (2s)\n  2 failing"), (Some(41), Some(2)));
}

#[test]
fn an_output_without_counts_is_no_test_run() {
    assert!(counted("ok  \tpayments\t0.2s\nPASS").is_none());
    assert!(counted("Compiling board v0.1.0\nFinished in 41s").is_none());
}

#[test]
fn only_a_command_that_runs_tests_records_an_outcome() {
    let output = "test result: ok. 41 passed; 0 failed";
    let found = outcome("cargo test -p payments", output, true).unwrap();
    assert_eq!(found.get("passed").and_then(Value::as_f64), Some(41.0));
    assert_eq!(found.get("failed").and_then(Value::as_f64), Some(0.0));
    assert_eq!(text(&found, "command"), "cargo test -p payments");
    assert!(outcome("cat results.txt", output, true).is_none());
}

#[test]
fn the_command_kept_is_its_first_line_cut_short() {
    let long = format!("npm test {}\nsecond line", "x".repeat(400));
    let found = outcome(&long, "5 passed", false).unwrap();
    assert_eq!(text(&found, "command").chars().count(), 200);
    assert_eq!(found.get("ok"), Some(&Value::Bool(false)));
}
