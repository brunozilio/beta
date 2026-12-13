use super::*;
use json::Value;

#[test]
fn a_saved_turn_comes_back_with_its_call_closed() {
    let messages = vec![
        Message {
            role: Role::User,
            blocks: vec![Block::Text("rode os testes".to_string())],
        },
        Message {
            role: Role::Assistant,
            blocks: vec![
                Block::Text("Rodando.".to_string()),
                Block::ToolUse {
                    id: "t1".to_string(),
                    name: "Bash".to_string(),
                    input: json::parse(r#"{"command":"cargo test"}"#).unwrap_or(Value::Null),
                },
            ],
        },
        Message {
            role: Role::User,
            blocks: vec![Block::ToolResult {
                id: "t1".to_string(),
                content: "ok".to_string(),
                is_error: false,
                images: None,
            }],
        },
    ];
    let items = items(&messages, &[(2, "1.2s".to_string())]);
    assert_eq!(items.len(), 4);
    assert_eq!(items[0], Item::User("rode os testes".to_string()));
    let Item::Call(call) = &items[2] else {
        unreachable!("the third item is the call");
    };
    assert_eq!(call.summary, "Bash(cargo test)");
    assert_eq!(call.outcome, Some((true, "ok".to_string())));
    assert_eq!(items[3], Item::Note("1.2s".to_string()));
}
