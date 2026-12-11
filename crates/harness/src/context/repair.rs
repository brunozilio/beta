use sdk::{Block, Message, Role};

fn ids(message: Option<&Message>, role: Role, used: bool) -> Vec<String> {
    let Some(message) = message.filter(|message| message.role == role) else {
        return Vec::new();
    };
    let id = |block: &Block| match block {
        Block::ToolUse { id, .. } if used => Some(id.clone()),
        Block::ToolResult { id, .. } if !used => Some(id.clone()),
        _ => None,
    };
    message.blocks.iter().filter_map(id).collect()
}

fn paired(messages: &[Message]) -> Vec<Message> {
    let mut kept = Vec::with_capacity(messages.len());
    for (at, message) in messages.iter().enumerate() {
        let answered = ids(messages.get(at + 1), Role::User, false);
        let asked = match at {
            0 => Vec::new(),
            _ => ids(messages.get(at - 1), Role::Assistant, true),
        };
        let keep = |block: &Block| match block {
            Block::ToolUse { id, .. } => answered.contains(id),
            Block::ToolResult { id, .. } => asked.contains(id),
            _ => true,
        };
        let mut blocks: Vec<Block> = message.blocks.iter().filter(|b| keep(b)).cloned().collect();
        if message.role == Role::User {
            blocks.sort_by_key(|block| !matches!(block, Block::ToolResult { .. }));
        }
        kept.push(Message {
            role: message.role,
            blocks,
        });
    }
    kept
}

fn merged(messages: Vec<Message>) -> Vec<Message> {
    let mut joined: Vec<Message> = Vec::with_capacity(messages.len());
    let filled = messages
        .into_iter()
        .filter(|message| !message.blocks.is_empty());
    for message in filled {
        match joined.last_mut() {
            Some(last) if last.role == message.role => last.blocks.extend(message.blocks),
            None if message.role == Role::Assistant => {}
            _ => joined.push(message),
        }
    }
    joined
}

pub fn repair(messages: Vec<Message>) -> Vec<Message> {
    let mut current = merged(messages);
    loop {
        let next = merged(paired(&current));
        if next == current {
            return current;
        }
        current = next;
    }
}

#[cfg(test)]
mod tests {
    use super::repair;
    use sdk::{Block, Message, Role};

    fn said(role: Role, text: &str) -> Message {
        Message {
            role,
            blocks: vec![Block::Text(text.to_string())],
        }
    }

    fn call(id: &str) -> Block {
        Block::ToolUse {
            id: id.to_string(),
            name: "bash".to_string(),
            input: json::Value::Null,
        }
    }

    fn result(id: &str) -> Block {
        Block::ToolResult {
            id: id.to_string(),
            content: format!("out {id}"),
            is_error: false,
            images: None,
        }
    }

    fn with(role: Role, blocks: Vec<Block>) -> Message {
        Message { role, blocks }
    }

    #[test]
    fn a_whole_conversation_comes_back_unchanged() {
        let whole = vec![
            said(Role::User, "hi"),
            with(Role::Assistant, vec![call("a")]),
            with(Role::User, vec![result("a")]),
            said(Role::Assistant, "done"),
        ];
        assert_eq!(repair(whole.clone()), whole);
    }

    #[test]
    fn a_call_whose_result_was_removed_goes_and_so_does_a_result_without_its_call() {
        let edited = vec![
            said(Role::User, "hi"),
            with(Role::Assistant, vec![Block::Text("look".into()), call("a")]),
            said(Role::User, "next"),
            with(Role::Assistant, vec![call("b")]),
            with(Role::User, vec![result("b"), result("z")]),
        ];
        let repaired = repair(edited);
        assert_eq!(
            repaired,
            vec![
                said(Role::User, "hi"),
                said(Role::Assistant, "look"),
                said(Role::User, "next"),
                with(Role::Assistant, vec![call("b")]),
                with(Role::User, vec![result("b")]),
            ]
        );
    }

    #[test]
    fn emptied_messages_go_neighbours_of_one_role_join_and_the_first_is_the_persons() {
        let edited = vec![
            said(Role::Assistant, "orphan answer"),
            with(Role::User, vec![result("gone")]),
            said(Role::User, "first"),
            said(Role::User, "second"),
            with(Role::Assistant, Vec::new()),
            said(Role::Assistant, "reply"),
        ];
        assert_eq!(
            repair(edited),
            vec![
                with(
                    Role::User,
                    vec![Block::Text("first".into()), Block::Text("second".into())]
                ),
                said(Role::Assistant, "reply"),
            ]
        );
    }

    #[test]
    fn results_come_before_the_text_of_their_message() {
        let edited = vec![
            said(Role::User, "hi"),
            with(Role::Assistant, vec![call("a")]),
            with(
                Role::User,
                vec![Block::Reminder("note".into()), result("a")],
            ),
        ];
        let repaired = repair(edited);
        assert_eq!(
            repaired[2].blocks,
            vec![result("a"), Block::Reminder("note".into())]
        );
    }

    #[test]
    fn nothing_left_is_an_empty_context() {
        assert!(repair(vec![said(Role::Assistant, "alone")]).is_empty());
        assert!(repair(Vec::new()).is_empty());
    }
}
