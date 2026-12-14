use super::{Declared, Owned, input, put_result, take_result, taken};
use json::Value;
use sdk::hook::{Agents, Event, HookResult};
use sdk::{Attempt, Past};
use testkit::Memory;

fn declared(event: &str) -> Declared {
    Declared {
        name: "frozen".into(),
        event: event.into(),
        tools: Some(vec!["Edit".into()]),
        agents: Agents::Subagents,
    }
}

fn listed(declared: &Declared) -> Value {
    Value::Object(vec![("hooks".into(), Value::Array(vec![declared.put()]))])
}

#[test]
fn a_hook_declaration_crosses_the_wire_unchanged() {
    for event in ["PreToolUse", "SessionStart", "TaskCreated"] {
        assert_eq!(
            taken(&listed(&declared(event))).unwrap(),
            vec![declared(event)]
        );
    }
}

#[test]
fn a_hook_on_an_event_a_plugin_cannot_hear_is_refused() {
    for event in ["ModelStream", "UserPromptSubmit", ""] {
        assert!(taken(&listed(&declared(event))).is_err(), "{event}");
    }
}

#[test]
fn a_tool_attempt_reaches_the_plugin_as_the_program_saw_it() {
    let files = Memory::default();
    let args = testkit::args(r#"{"command":"rm a"}"#);
    let paths = vec!["/work/a".to_string()];
    let attempt = Attempt {
        tool: "Bash",
        args: &args,
        read_only: false,
        edits: false,
        paths: &paths,
        root: "/work",
        files: &files,
        skill: Some("init"),
    };
    let past = [Past {
        tool: "Read".into(),
        args: "{}".into(),
        ok: true,
    }];
    let event = Event::PreToolUse {
        attempt: &attempt,
        past: &past,
    };
    let sent = input(&event).unwrap();
    let owned = Owned::of("PreToolUse", &sent).unwrap();
    owned.with(&files, |again| match again {
        Event::PreToolUse { attempt, past } => {
            assert_eq!(attempt.tool, "Bash");
            assert_eq!(attempt.args, &args);
            assert_eq!(attempt.paths, ["/work/a".to_string()]);
            assert_eq!(attempt.skill, Some("init"));
            assert_eq!(past[0].tool, "Read");
        }
        other => panic!("{}", other.name()),
    });
}

#[test]
fn a_hook_answer_keeps_what_a_plugin_may_answer() {
    let result = HookResult {
        context: Some("read this".into()),
        show: Some("shown".into()),
        block: Some("no".into()),
        confirm: Some("sure?".into()),
        allow: true,
        ..HookResult::default()
    };
    assert_eq!(take_result(&put_result(&result)).unwrap(), result);
    assert_eq!(take_result(&Value::Null).unwrap(), HookResult::default());
    assert!(take_result(&Value::String("x".into())).is_err());
}
