use super::{ABOUT, inherited};
use sdk::{Block, Message, Role};

fn said(role: Role, block: Block) -> Message {
    Message {
        role,
        blocks: vec![block],
    }
}

#[test]
fn a_fork_inherits_the_conversation_without_the_call_that_started_it() {
    let call = Block::ToolUse {
        id: "c1".to_string(),
        name: "agent".to_string(),
        input: json::Value::Null,
    };
    let seen = vec![
        said(Role::User, Block::Text("fix the proxy".to_string())),
        said(Role::Assistant, call),
    ];
    let forked = inherited(&seen, "forked");
    assert_eq!(forked.len(), 2);
    assert_eq!(forked[0], seen[0]);
    assert_eq!(forked[1].role, Role::Assistant);
    assert!(inherited(&[], "forked").is_empty());
}

#[test]
fn the_core_s_own_description_names_no_tool_of_a_channel() {
    for named in ["SendMessage", "ListAgents"] {
        assert!(!ABOUT.contains(named), "{named}");
    }
}
