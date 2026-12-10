use super::*;
use sdk::{Block, Message, Role, Show};

#[test]
fn a_result_pairs_with_the_oldest_open_call_of_its_tool() {
    let mut calls = Calls::default();
    let args = json::parse(r#"{"command":"ls"}"#).unwrap();
    let call = |name| Show::Call {
        name,
        args: &args,
        preview: None,
    };
    let first = calls.event(&call("bash")).unwrap();
    let second = calls.event(&call("bash")).unwrap();
    let done = calls
        .event(&Show::Result {
            name: "bash",
            ok: true,
            text: "a",
            preview: None,
        })
        .unwrap();
    assert_eq!(whole_id(&first), 1);
    assert_eq!(whole_id(&second), 2);
    assert_eq!(whole_id(&done), 1);
}

fn whole_id(value: &json::Value) -> u64 {
    crate::value::whole(value, "id").unwrap()
}

#[test]
fn the_agent_tool_is_shown_by_its_own_events() {
    let mut calls = Calls::default();
    let args = json::Value::Null;
    let shown = Show::Call {
        name: "agent",
        args: &args,
        preview: None,
    };
    assert_eq!(calls.event(&shown), None);
}

#[test]
fn a_subagent_s_events_name_its_thread_and_its_text_joins_per_thread() {
    let mut calls = Calls::default();
    let args = json::parse(r#"{"prompt":"look"}"#).unwrap();
    let start = Show::AgentStart {
        id: "explore-1",
        agent: "explore",
        label: "Look",
        args: &args,
    };
    let started = calls.event(&start).unwrap();
    assert_eq!(text(&started, "id"), "explore-1");
    assert_eq!(text(&started, "prompt"), "look");
    let piece = |id, words| Show::AgentText { id, text: words };
    let mut history = Vec::new();
    for (id, words) in [
        ("explore-1", "Fo"),
        ("explore-1", "und"),
        ("explore-2", "x"),
    ] {
        merge(&mut history, calls.event(&piece(id, words)).unwrap());
    }
    assert_eq!(history.len(), 2);
    assert_eq!(text(&history[0], "text"), "Found");
    let result = Show::AgentResult {
        id: "explore-1",
        ok: false,
        text: "boom",
    };
    let shown = calls.event(&result).unwrap();
    assert_eq!(text(&shown, "kind"), "agent_result");
    assert_eq!(shown.get("ok"), Some(&json::Value::Bool(false)));
}

#[test]
fn streamed_pieces_join_into_one_item() {
    let mut history = Vec::new();
    merge(&mut history, piece_of("text", "Hel"));
    merge(&mut history, piece_of("text", "lo"));
    merge(&mut history, piece_of("thinking", "hm"));
    merge(&mut history, piece_of("text", "!"));
    assert_eq!(history.len(), 3);
    assert_eq!(text(&history[0], "text"), "Hello");
}

#[test]
fn a_saved_conversation_replays_as_events() {
    let input = json::parse(r#"{"command":"ls"}"#).unwrap();
    let messages = vec![
        Message {
            role: Role::User,
            blocks: vec![Block::Reminder("hidden".into()), Block::Text("list".into())],
        },
        Message {
            role: Role::Assistant,
            blocks: vec![
                Block::Text("Sure".into()),
                Block::ToolUse {
                    id: "t1".into(),
                    name: "bash".into(),
                    input,
                },
            ],
        },
        Message {
            role: Role::User,
            blocks: vec![Block::ToolResult {
                id: "t1".into(),
                content: "a.rs".into(),
                is_error: false,
                images: None,
            }],
        },
    ];
    let kinds: Vec<String> = history(&messages)
        .iter()
        .map(|event| text(event, "kind").to_string())
        .collect();
    assert_eq!(kinds, ["user", "text", "call", "result"]);
}
