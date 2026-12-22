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
    let found = outcome("cargo test -p payments", (output, true), true).unwrap();
    assert_eq!(found.get("passed").and_then(Value::as_f64), Some(41.0));
    assert_eq!(found.get("failed").and_then(Value::as_f64), Some(0.0));
    assert_eq!(text(&found, "command"), "cargo test -p payments");
    assert!(outcome("cat results.txt", (output, true), true).is_none());
}

#[test]
fn the_command_kept_is_its_first_line_cut_short() {
    let long = format!("npm test {}\nsecond line", "x".repeat(400));
    let found = outcome(&long, ("5 passed", false), true).unwrap();
    assert_eq!(text(&found, "command").chars().count(), 200);
    assert_eq!(found.get("ok"), Some(&Value::Bool(true)));
}

fn told(command: &str, output: &str, ok: bool) -> Option<(Option<f64>, Option<f64>, bool)> {
    let found = outcome(command, (output, ok), true)?;
    let count = |name: &str| found.get(name).and_then(Value::as_f64);
    let fine = found.get("ok") == Some(&Value::Bool(true));
    Some((count("passed"), count("failed"), fine))
}

const OK: &str = "test result: ok. 2 passed; 0 failed";

#[test]
fn what_a_heredoc_a_reader_or_a_folder_says_of_tests_runs_none() {
    for command in [
        "cat > /tmp/a.py <<'E'\nimport unittest\ncheck()\nE",
        "grep -c 'test result' /tmp/a.log",
        "cd api/tests && ls",
        "git log --grep test",
        "echo test",
    ] {
        assert_eq!(told(command, OK, true), None, "{command}");
    }
}

#[test]
fn the_command_named_is_the_one_that_ran_the_tests() {
    let command = "cat > /tmp/a.py <<'E'\ncheck\nE\npython3 /tmp/a.py; cd web && node --test test/a.test.js 2>&1 | tail -9";
    let found = outcome(command, ("# pass 5\n# fail 0", true), true).unwrap();
    assert_eq!(text(&found, "command"), "node --test test/a.test.js");
    assert_eq!(found.get("wide").and_then(Value::as_f64), Some(1.0));
}

#[test]
fn a_whole_gate_is_wider_than_a_runner_and_a_runner_than_a_part_of_it() {
    let wide = |command: &str| {
        let found = outcome(command, (OK, true), true).unwrap();
        found.get("wide").and_then(Value::as_f64).unwrap()
    };
    for command in [
        "make check",
        "make -j4 test",
        "just test",
        "./gradlew check",
    ] {
        assert_eq!(wide(command), 3.0, "{command}");
    }
    for command in [
        "cargo test",
        "cargo test --workspace",
        "npm test",
        "go test ./...",
        "timeout 60 pytest -q",
    ] {
        assert_eq!(wide(command), 2.0, "{command}");
    }
    for command in [
        "cargo test -p pay",
        "cargo test refunds",
        "npm test -- a.spec.ts",
        "npx jest src/a.test.js",
        "pytest tests/a.py",
        "python3 -m pytest tests/a.py",
    ] {
        assert_eq!(wide(command), 1.0, "{command}");
    }
}

#[test]
fn a_total_that_was_cut_or_mixed_says_passed_or_failed_without_a_number() {
    let cut = format!("{OK}\n... 90 lines (900 characters) left out here\n{OK}");
    assert_eq!(told("cargo test", &cut, true), Some((None, None, true)));
    let tail = format!("{OK}\n{OK}");
    assert_eq!(
        told("cargo test 2>&1 | tail -2", &tail, true),
        Some((None, None, true))
    );
    assert_eq!(
        told("cargo test 2>&1 | tail -9", &tail, true),
        Some((Some(4.0), Some(0.0), true))
    );
    let mixed = format!("{OK}\n# pass 7\n# fail 0");
    assert_eq!(told("make check", &mixed, true), Some((None, None, true)));
    let broken = "test result: FAILED. 1 passed; 1 failed\n# pass 7";
    assert_eq!(told("make check", broken, false), Some((None, None, false)));
    assert_eq!(
        told(
            "cargo test > /tmp/a.log; grep -n 'test result' /tmp/a.log",
            "4:test result: ok. 9 passed; 0 failed\n8:test result: ok. 0 passed; 0 failed",
            true
        ),
        Some((Some(9.0), Some(0.0), true))
    );
}

#[test]
fn a_run_that_prints_no_count_is_judged_by_its_own_status_or_not_at_all() {
    let logged = "make check > /tmp/a.log 2>&1; echo exit $?; tail -5 /tmp/a.log";
    assert_eq!(
        told(logged, "exit 0\nfail 0", true),
        Some((None, None, true))
    );
    assert_eq!(
        told(logged, "exit 2\nfail 0", true),
        Some((None, None, false))
    );
    assert_eq!(
        told("make check > /tmp/a.log; tail -5 /tmp/a.log", "done", true),
        None
    );
    assert_eq!(told("make check | tail -5", "done", true), None);
    assert_eq!(told("make check", "", true), Some((None, None, true)));
    assert_eq!(
        told("make check && echo fine", "fine", true),
        Some((None, None, true))
    );
    assert_eq!(
        told("cargo test", "error[E0425]", false),
        Some((None, None, false))
    );
    assert_eq!(told("cargo test --no-run", "", true), None);
    assert_eq!(told("./check-env.sh", "", true), None);
    assert_eq!(
        told("cargo test", "test result: ok. 0 passed; 0 failed", true),
        None
    );
}

#[test]
fn the_line_that_counts_suites_does_not_make_a_gate_s_total_unknown() {
    let jest = "Test Suites: 3 passed, 3 total\nTests:       41 passed, 41 total";
    assert_eq!(
        told("make test", jest, true),
        Some((Some(41.0), Some(0.0), true))
    );
}

#[test]
fn a_call_that_failed_for_another_command_does_not_fail_the_tests_it_ran() {
    let mixed = "node --test 2>&1 | tail -9; ls /none";
    let said = told(mixed, "# pass 9\n# fail 0", false);
    assert_eq!(said, Some((Some(9.0), Some(0.0), true)));
}
