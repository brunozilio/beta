use super::{Declared, Owned, input, put_result, take_result, taken};
use json::Value;
use sdk::hook::{Agents, Event, HookResult, Work};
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

fn restore() -> Work {
    Work::Tool {
        tool: "Bash".into(),
        args: testkit::args(r#"{"command":"git checkout -- a"}"#),
    }
}

fn answer(run: &str) -> Value {
    json::parse(&format!(r#"{{"context":"read this","run":{run}}}"#)).unwrap()
}

#[test]
fn a_hook_answer_keeps_what_a_plugin_may_answer() {
    let result = HookResult {
        context: Some("read this".into()),
        show: Some("shown".into()),
        block: Some("no".into()),
        confirm: Some("sure?".into()),
        allow: true,
        run: vec![restore(), Work::Message("check the tests again".into())],
        ..HookResult::default()
    };
    assert_eq!(take_result(&put_result(&result).unwrap()).unwrap(), result);
    assert_eq!(take_result(&Value::Null).unwrap(), HookResult::default());
    assert!(take_result(&Value::String("x".into())).is_err());
}

#[test]
fn an_answer_without_run_asks_for_no_work() {
    let older = json::parse(r#"{"context":"read this","show":null}"#).unwrap();
    let taken = take_result(&older).unwrap();
    assert_eq!(taken, HookResult::context("read this"));
    assert_eq!(take_result(&answer("null")).unwrap().run, Vec::new());
    assert_eq!(take_result(&answer("[]")).unwrap().run, Vec::new());
}

#[test]
fn the_work_of_an_answer_is_written_as_the_protocol_says() {
    let result = HookResult {
        run: vec![restore(), Work::Message("again".into())],
        ..HookResult::default()
    };
    let written = put_result(&result).unwrap();
    let expected = r#"[{"kind":"tool","tool":"Bash","args":{"command":"git checkout -- a"}},{"kind":"message","text":"again"}]"#;
    assert_eq!(written.get("run"), Some(&json::parse(expected).unwrap()));
}

#[test]
fn a_plugin_hook_cannot_ask_for_an_agent() {
    let result = HookResult {
        run: vec![Work::Agent {
            agent: "explore".into(),
            prompt: "look".into(),
        }],
        ..HookResult::default()
    };
    let refused = put_result(&result).unwrap_err();
    assert!(refused.contains("cannot ask for an agent"), "{refused}");
    let sent = answer(r#"[{"kind":"agent","agent":"explore","prompt":"look"}]"#);
    let refused = take_result(&sent).unwrap_err();
    assert!(refused.contains("cannot ask for an agent"), "{refused}");
}

#[test]
fn work_that_is_not_a_message_or_a_tool_call_is_refused() {
    for run in [
        r#"{"kind":"tool","tool":"Bash","args":{}}"#,
        r#"["git status"]"#,
        r#"[{"tool":"Bash","args":{}}]"#,
        r#"[{"kind":"tool","tool":"Bash"}]"#,
        r#"[{"kind":"tool","tool":"Bash","args":"git status"}]"#,
        r#"[{"kind":"tool","tool":" ","args":{}}]"#,
        r#"[{"kind":"tool","tool":7,"args":{}}]"#,
        r#"[{"kind":"message","text":""}]"#,
        r#"[{"kind":"message"}]"#,
        r#"[{"kind":"shell","text":"x"}]"#,
        r#"[{}]"#,
    ] {
        let refused = take_result(&answer(run)).unwrap_err();
        assert!(refused.contains("each entry of run"), "{run}: {refused}");
    }
}

#[test]
fn an_answer_asks_for_a_few_pieces_of_work_at_most() {
    let entry = r#"{"kind":"message","text":"again"}"#;
    let listed = |count: usize| format!("[{}]", vec![entry; count].join(","));
    let most = super::work::MOST;
    assert_eq!(take_result(&answer(&listed(most))).unwrap().run.len(), most);
    let refused = take_result(&answer(&listed(most + 1))).unwrap_err();
    assert!(refused.contains("at most"), "{refused}");
}
