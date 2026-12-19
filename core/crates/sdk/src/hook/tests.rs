use super::{Agents, Ending, Event, HookResult, Replace, Update, Work};
use crate::extend::Past;
use crate::turn::{Block, Message, Role};
use json::Value;

fn said(role: Role, block: Block) -> Message {
    Message {
        role,
        blocks: vec![block],
    }
}

fn call(id: &str) -> Message {
    said(
        Role::Assistant,
        Block::ToolUse {
            id: id.to_string(),
            name: "look".to_string(),
            input: Value::Null,
        },
    )
}

fn result(id: &str) -> Message {
    said(
        Role::User,
        Block::ToolResult {
            id: id.to_string(),
            content: "seen".to_string(),
            is_error: false,
            images: None,
        },
    )
}

fn text(role: Role, text: &str) -> Message {
    said(role, Block::Text(text.to_string()))
}

#[test]
fn every_event_is_named_in_pascal_case_and_a_custom_one_by_its_own_name() {
    let input = Value::Null;
    let events = [
        (Event::SessionStart { resumed: true }, "SessionStart"),
        (Event::SessionEnd, "SessionEnd"),
        (Event::PreModelCall { calls: 2 }, "PreModelCall"),
        (Event::Stop { answer: "done" }, "Stop"),
        (
            Event::TurnEnd {
                outcome: Ending::Cancelled,
                began_ms: 0,
                asked: 0,
                first_edit_ms: None,
                calls: &[],
            },
            "TurnEnd",
        ),
        (Event::Idle, "Idle"),
        (
            Event::Compact {
                focus: "the proxy",
                window: 0,
            },
            "Compact",
        ),
        (
            Event::SettingsSaved {
                config: &input,
                changed: true,
            },
            "SettingsSaved",
        ),
        (Event::FolderAdded { folder: "/shared" }, "FolderAdded"),
        (
            Event::Custom {
                name: "SessionNameSet",
                input: &input,
            },
            "SessionNameSet",
        ),
    ];
    for (event, name) in events {
        assert_eq!(event.name(), name);
    }
}

#[test]
fn only_the_tool_events_name_a_tool_and_only_the_guarding_ones_fail_closed() {
    let past = Past {
        tool: "Bash".to_string(),
        args: "{}".to_string(),
        ok: true,
    };
    let after = Event::PostToolUse {
        past: &past,
        text: "ok",
    };
    assert_eq!(after.tool(), Some("Bash"));
    assert!(!after.guards());
    assert_eq!(Event::Idle.tool(), None);
    let message = text(Role::User, "hi");
    let prompt = Event::UserPromptSubmit {
        text: "hi",
        message: &message,
        room: crate::hook::Room::default(),
    };
    assert!(prompt.guards());
}

#[test]
fn an_update_gives_the_next_hook_the_new_value_only_when_it_fits_the_event() {
    let system = Update::System("shorter".to_string());
    let built = Event::SystemPrompt {
        system: "long",
        agents: &[],
        skills: &[],
    };
    match built.updated(&system) {
        Some(Event::SystemPrompt { system, .. }) => assert_eq!(system, "shorter"),
        _ => panic!("the system prompt should change"),
    }
    let report = Update::Report("brief".to_string());
    assert!(built.updated(&report).is_none());
    let args = json::Value::Null;
    let start = Event::SubagentStart {
        agent: "scout",
        thread: "scout-1",
        prompt: "look",
        fork: true,
        args: &args,
        root: "/work",
        messages: &[],
    };
    let prompt = Update::Prompt("look closer".to_string());
    match start.updated(&prompt) {
        Some(Event::SubagentStart { prompt, fork, .. }) => {
            assert_eq!((prompt, fork), ("look closer", true))
        }
        _ => panic!("the prompt should change"),
    }
    let root = Update::Root("/work/tree".to_string());
    match start.updated(&root) {
        Some(Event::SubagentStart { root, prompt, .. }) => {
            assert_eq!((root, prompt), ("/work/tree", "look"))
        }
        _ => panic!("the root should change"),
    }
}

#[test]
fn a_scope_covers_the_main_agent_its_subagents_or_both() {
    assert!(Agents::All.covers(true) && Agents::All.covers(false));
    assert!(Agents::Main.covers(true) && !Agents::Main.covers(false));
    assert!(Agents::Subagents.covers(false) && !Agents::Subagents.covers(true));
}

#[test]
fn a_replacement_swaps_the_range_it_names_for_its_messages() {
    let mut messages = vec![
        text(Role::User, "one"),
        text(Role::Assistant, "two"),
        text(Role::User, "three"),
    ];
    let replace = Replace {
        from: 0,
        to: Some(2),
        with: vec![text(Role::User, "summary")],
    };
    replace.applied(&mut messages).unwrap();
    assert_eq!(
        messages,
        vec![text(Role::User, "summary"), text(Role::User, "three")]
    );
}

#[test]
fn a_replacement_outside_the_conversation_or_that_orphans_a_result_changes_nothing() {
    let mut messages = vec![text(Role::User, "go"), call("a"), result("a")];
    let before = messages.clone();
    let outside = Replace {
        from: 2,
        to: Some(5),
        with: Vec::new(),
    };
    assert!(
        outside
            .applied(&mut messages)
            .unwrap_err()
            .contains("outside")
    );
    let orphan = Replace {
        from: 0,
        to: Some(2),
        with: vec![text(Role::User, "summary")],
    };
    assert!(
        orphan
            .applied(&mut messages)
            .unwrap_err()
            .contains("without its call")
    );
    assert_eq!(messages, before);
    let whole = Replace {
        from: 0,
        to: None,
        with: vec![text(Role::User, "summary")],
    };
    whole.applied(&mut messages).unwrap();
    assert_eq!(messages.len(), 1);
}

#[test]
fn a_replacement_that_leaves_a_call_without_its_result_changes_nothing() {
    let mut messages = vec![text(Role::User, "go"), call("a"), result("a")];
    let before = messages.clone();
    let unanswered = Replace {
        from: 2,
        to: None,
        with: vec![text(Role::User, "carry on")],
    };
    let refused = unanswered.applied(&mut messages).unwrap_err();
    assert!(refused.contains("a call without its result"), "{refused}");
    let apart = Replace {
        from: 2,
        to: Some(2),
        with: vec![text(Role::User, "wait"), text(Role::Assistant, "ok")],
    };
    assert!(apart.applied(&mut messages).is_err());
    assert_eq!(messages, before);
}

#[test]
fn a_replacement_may_end_on_a_call_still_running_and_leave_an_older_gap_as_it_was() {
    let mut running = vec![text(Role::User, "go"), call("a")];
    let summary = Replace {
        from: 0,
        to: Some(1),
        with: vec![text(Role::User, "summary")],
    };
    summary.applied(&mut running).unwrap();
    assert_eq!(running, vec![text(Role::User, "summary"), call("a")]);
    let mut broken = vec![call("a"), text(Role::User, "killed"), text(Role::User, "x")];
    let tail = Replace {
        from: 2,
        to: None,
        with: vec![text(Role::User, "later")],
    };
    tail.applied(&mut broken).unwrap();
    assert_eq!(broken.len(), 3);
}

#[test]
fn an_answer_built_from_one_field_holds_only_that_field() {
    assert!(HookResult::default().is_empty());
    let blocked = HookResult::block("no");
    assert_eq!(blocked.block.as_deref(), Some("no"));
    assert!(blocked.context.is_none() && !blocked.allow);
    let context = HookResult::context("run the tests");
    assert_eq!(context.context.as_deref(), Some("run the tests"));
    let updated = HookResult::update(Update::Prompt("hi".to_string()));
    assert_eq!(updated.update, Some(Update::Prompt("hi".to_string())));
    let later = HookResult {
        run: vec![Work::Message("wake".to_string())],
        ..HookResult::default()
    };
    assert!(!later.is_empty());
}

#[test]
fn request_updates_add_up_field_by_field_and_reach_the_next_hook() {
    let first = Update::Request {
        system: Some("short".to_string()),
        messages: None,
    };
    let later = Update::Request {
        system: None,
        messages: Some(vec![text(Role::User, "hi")]),
    };
    let both = first.then(later);
    let kept = [text(Role::User, "hello")];
    let event = Event::ModelRequest {
        system: "long",
        messages: &kept,
    };
    match event.updated(&both) {
        Some(Event::ModelRequest { system, messages }) => {
            assert_eq!((system, messages.len()), ("short", 1));
            assert_eq!(messages[0], text(Role::User, "hi"));
        }
        _ => unreachable!(),
    }
}
