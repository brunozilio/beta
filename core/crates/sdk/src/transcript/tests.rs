use super::{message_from, message_json};
use crate::turn::Image;
use crate::{Block, Message, Role};

fn every_block() -> Vec<Block> {
    let image = Image {
        media_type: "image/png".to_string(),
        data: "AAAA".to_string(),
    };
    vec![
        Block::Text("hi \"there\"\n".to_string()),
        Block::Reminder("remember".to_string()),
        Block::Image(image.clone()),
        Block::ToolUse {
            id: "1".to_string(),
            name: "read".to_string(),
            input: json::parse(r#"{"path":"a.rs","limit":3}"#).unwrap(),
        },
        Block::ToolResult {
            id: "1".to_string(),
            content: "text".to_string(),
            is_error: true,
            images: Some(vec![image]),
        },
        Block::ToolResult {
            id: "2".to_string(),
            content: String::new(),
            is_error: false,
            images: None,
        },
        Block::Thinking {
            text: "hm".to_string(),
            payload: Some("sig".to_string()),
            origin: None,
        },
        Block::Native {
            origin: "responses".to_string(),
            item: json::parse(r#"{"type":"reasoning"}"#).unwrap(),
        },
    ]
}

#[test]
fn every_kind_of_block_survives_saving_and_loading() {
    let message = Message {
        role: Role::Assistant,
        blocks: every_block(),
    };
    let saved = message_json(&message).to_json();
    assert_eq!(message_from(&json::parse(&saved).unwrap()), Ok(message));
}

#[test]
fn an_unknown_block_or_role_is_an_error_instead_of_a_guess() {
    let block = json::parse(r#"{"role":"user","blocks":[{"type":"video"}]}"#).unwrap();
    assert!(message_from(&block).is_err());
    let role = json::parse(r#"{"role":"system","blocks":[]}"#).unwrap();
    assert!(message_from(&role).is_err());
}
