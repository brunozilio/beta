use super::{judge, judged, polled};
use crate::testing::parsed;
use crate::value::{object, string, text};
use json::Value;

fn ran(command: &str, output: &str) -> Value {
    object(vec![
        ("kind", string("tool")),
        ("name", string("Bash")),
        ("status", string("failed")),
        ("ok", Value::Bool(false)),
        ("input", object(vec![("command", string(command))])),
        ("output", string(output)),
    ])
}

fn read(command: &str, output: &str) -> (String, String, String) {
    let mut item = ran(command, output);
    judge(&mut item);
    let part = |name: &str| text(&item, name).to_string();
    (part("status"), part("quiet"), part("why"))
}

fn told(status: &str, quiet: &str, why: &str) -> (String, String, String) {
    (status.to_string(), quiet.to_string(), why.to_string())
}

#[test]
fn a_search_that_found_nothing_is_done_and_everything_else_stays_a_failure() {
    let merged = "exit status 1:\nAlready up to date.\n===";
    let command = "git merge origin/main | tail -15; echo ===; grep -rn none src";
    assert_eq!(read(command, merged), told("done", "nothing", ""));
    assert_eq!(
        read("diff a b", "exit status 1:\n< a"),
        told("done", "differs", "")
    );
    assert_eq!(
        read("grep none src", "exit status 2:\ngrep: src: No such file"),
        told("failed", "", "")
    );
    assert_eq!(
        read("grep none src", "blocked by the guardrail: src"),
        told("failed", "", "")
    );
    assert_eq!(read("npm test", "exit status 1:"), told("failed", "", ""));
}

#[test]
fn a_failure_keeps_its_status_and_the_last_line_that_explains_it() {
    let output = "exit status 101:\nerror: one\n\u{1b}[31merror: test failed, to rerun pass `-p board`\u{1b}[0m\nbye";
    let mut item = ran("cargo test", output);
    judge(&mut item);
    assert_eq!(item.get("exit"), Some(&Value::Number(101.0)));
    assert_eq!(
        text(&item, "why"),
        "error: test failed, to rerun pass `-p board`"
    );
    assert_eq!(text(&item, "output"), output);
}

#[test]
fn a_command_read_from_the_background_is_judged_the_same_way() {
    let items = |command: &str, status: &str| {
        let started = r#"{"kind":"tool","name":"Bash","status":"done","input":{"command":"COMMAND"},"output":"Started job_1 in the background. Read"}"#;
        let polled = r#"{"kind":"tool","name":"TaskOutput","status":"done","input":{"task_id":"job_1"},"output":"exited with status STATUS\nerror: no"}"#;
        vec![
            parsed(&started.replace("COMMAND", command)),
            parsed(&polled.replace("STATUS", status)),
        ]
    };
    let mut quiet = items("grep none src", "1");
    polled(&mut quiet);
    assert_eq!(text(&quiet[1], "quiet"), "nothing");
    let mut failed = items("make", "2");
    judged(&mut failed);
    judged(&mut failed);
    assert_eq!(
        (text(&failed[1], "quiet"), text(&failed[1], "why")),
        ("", "error: no")
    );
    let mut fine = items("make", "0");
    polled(&mut fine);
    assert_eq!(fine[1].get("exit"), None);
}

#[test]
fn a_command_that_went_on_without_a_program_is_done_and_names_it() {
    let mut item = ran("gh pr list | cat", "sh: line 1: gh: command not found");
    crate::value::set(&mut item, "status", string("done"));
    judge(&mut item);
    assert_eq!(
        (text(&item, "status"), text(&item, "missing")),
        ("done", "gh")
    );
    let mut plain = ran("ls", "a.rs");
    crate::value::set(&mut plain, "status", string("done"));
    judge(&mut plain);
    assert_eq!(plain.get("missing"), None);
}
