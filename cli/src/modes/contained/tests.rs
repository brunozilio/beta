use super::super::{Current, judge, named};
use crate::hooks::guardrails;
use crate::hooks::reminders::testing::{Bed, fired};
use json::Value;
use sdk::Attempt;
use sdk::hook::{Event, HookResult};

fn command(text: &str) -> Value {
    Value::Object(vec![(
        "command".to_string(),
        Value::String(text.to_string()),
    )])
}

fn judged(current: &Current, tool: &str, args: &Value, guarded: bool) -> HookResult {
    let bed = Bed::default();
    let attempt = Attempt {
        tool,
        args,
        read_only: false,
        edits: false,
        paths: &[],
        root: "/work",
        files: &bed.disk,
        skill: None,
    };
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &[],
    };
    let mut hooks = vec![judge(current)];
    if guarded {
        let all = guardrails::all(Vec::new(), &Value::Null, "/home/me", "/home/me/.store");
        hooks.splice(0..0, all.hooks);
    }
    fired(&hooks, &bed.ctx(), &event, true)
}

fn building() -> Current {
    let current = Current::default();
    current.set(named("accept_edits").unwrap());
    current.contained().begin();
    current
}

#[test]
fn only_a_build_the_container_holds_runs_its_commands_without_asking() {
    let test = command("npm test");
    let current = building();
    for tool in ["Bash", "Monitor"] {
        assert!(judged(&current, tool, &test, true).allow, "{tool}");
    }
    current.set(named("default").unwrap());
    assert!(!judged(&current, "Bash", &test, false).allow);
    let elsewhere = Current::default();
    elsewhere.set(named("accept_edits").unwrap());
    assert!(!judged(&elsewhere, "Bash", &test, false).allow);
}

#[test]
fn every_other_tool_is_asked_as_before_whatever_it_is_given() {
    let current = building();
    for tool in [
        "RunSlashCommand",
        "ConnectorPost",
        "ConnectorCall",
        "WebFetch",
        "BrowserClick",
        "TaskStop",
        "mcp__x__y",
    ] {
        let answer = judged(&current, tool, &command("npm test"), false);
        assert!(!answer.allow, "{tool}");
    }
    let socket = json::parse(r#"{"ws":{"url":"wss://a.b"}}"#).unwrap();
    assert!(!judged(&current, "Monitor", &socket, false).allow);
}

#[test]
fn a_command_that_leaves_or_writes_elsewhere_is_asked_as_before() {
    let current = building();
    for text in [
        "git push",
        "echo x > /etc/profile",
        "rm -rf /home/other",
        "touch ../other/a",
        "cp a.ts ~/a.ts",
        "echo $NPM_TOKEN",
    ] {
        assert!(
            !judged(&current, "Bash", &command(text), false).allow,
            "{text}"
        );
    }
    for text in ["echo x > /tmp/a", "rm -rf dist", "npm test > /dev/null"] {
        assert!(
            judged(&current, "Bash", &command(text), false).allow,
            "{text}"
        );
    }
}

#[test]
fn what_a_guardrail_asks_or_refuses_is_never_lifted() {
    let current = building();
    for text in [
        "echo x > .git/hooks/post-commit",
        "git config core.fsmonitor ./x",
        "echo x > .agents/settings.json",
    ] {
        let answer = judged(&current, "Bash", &command(text), true);
        assert!(answer.confirm.is_some(), "{text}");
    }
    let skipped = command("git commit --no-verify -m x");
    assert!(judged(&current, "Bash", &skipped, true).block.is_some());
}

#[test]
fn a_command_is_marked_once_and_not_when_the_person_was_asked() {
    let (current, test) = (building(), command("npm test"));
    let contained = current.contained();
    judged(&current, "Bash", &test, false);
    assert!(contained.ran("Bash", &test.to_json()));
    assert!(!contained.ran("Bash", &test.to_json()));
    judged(&current, "Bash", &test, false);
    contained.asked("Bash");
    assert!(!contained.ran("Bash", &test.to_json()));
}

#[test]
fn a_plan_runs_any_command_marked_to_see_the_task_read_only_and_a_build_takes_the_mark_away() {
    let (current, test) = (building(), command("npm test"));
    let contained = current.contained();
    current.set(named("plan").unwrap());
    assert!(judged(&current, "Bash", &test, true).allow);
    assert!(contained.frozen("Bash", &test) && contained.frozen("Bash", &command("rm -rf dist")));
    let write = json::parse(r#"{"file_path":"a","content":"x"}"#).unwrap();
    assert!(judged(&current, "Write", &write, false).block.is_some());
    let skipped = command("git commit --no-verify -m x");
    assert!(judged(&current, "Bash", &skipped, true).block.is_some());
    current.set(named("accept_edits").unwrap());
    assert!(judged(&current, "Bash", &test, false).allow);
    assert!(!contained.frozen("Bash", &test));
    let elsewhere = Current::default();
    elsewhere.set(named("plan").unwrap());
    assert!(judged(&elsewhere, "Bash", &test, false).block.is_some());
}
