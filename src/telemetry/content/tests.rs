use super::attributes;
use json::Value;
use sdk::{Block, Content, Image, Message, Role};

fn parsed(text: &str) -> Value {
    json::parse(text).unwrap()
}

fn found(sent: &[(&str, String)], key: &str) -> Option<String> {
    let pair = sent.iter().find(|(each, _)| *each == key);
    pair.map(|(_, value)| value.clone())
}

fn chat(system: Option<&str>) -> Content {
    let result = Block::ToolResult {
        id: "toolu_1".to_string(),
        content: "fn main() {}".to_string(),
        is_error: false,
        images: None,
    };
    Content::Chat {
        system: system.map(str::to_string),
        messages: vec![
            Message {
                role: Role::User,
                blocks: vec![result],
            },
            Message {
                role: Role::User,
                blocks: vec![
                    Block::Text("and now?".to_string()),
                    Block::Image(Image {
                        media_type: "image/png".to_string(),
                        data: "QUJD".to_string(),
                    }),
                ],
            },
        ],
        reply: vec![
            Block::Thinking {
                text: "check".to_string(),
                payload: None,
                origin: None,
            },
            Block::ToolUse {
                id: "toolu_2".to_string(),
                name: "Read".to_string(),
                input: parsed(r#"{"file_path":"a.rs"}"#),
            },
        ],
    }
}

#[test]
fn a_chat_sends_its_messages_as_gen_ai_parts_and_its_reply_with_the_finish_reason() {
    let sent = attributes(&chat(Some("Help.")), Some("tool_use"));
    assert_eq!(
        found(&sent, "gen_ai.system_instructions").as_deref(),
        Some(r#"[{"type":"text","content":"Help."}]"#)
    );
    assert_eq!(
        found(&sent, "gen_ai.input.messages").as_deref(),
        Some(concat!(
            r#"[{"role":"tool","parts":[{"type":"tool_call_response","id":"toolu_1"}]},"#,
            r#"{"role":"user","parts":[{"type":"text","content":"and now?"},"#,
            r#"{"type":"text","content":"[image image/png]"}]}]"#
        ))
    );
    assert_eq!(
        found(&sent, "gen_ai.output.messages").as_deref(),
        Some(concat!(
            r#"[{"role":"assistant","parts":[{"type":"reasoning","content":"check"},"#,
            r#"{"type":"tool_call","id":"toolu_2","name":"Read","arguments":{"file_path":"a.rs"}}],"#,
            r#""finish_reason":"tool_call"}]"#
        ))
    );
    let whole: String = sent.iter().map(|(_, value)| value.as_str()).collect();
    assert!(!whole.contains("fn main") && !whole.contains("QUJD"));
}

#[test]
fn the_system_prompt_is_left_out_when_it_was_already_sent() {
    let sent = attributes(&chat(None), None);
    assert_eq!(found(&sent, "gen_ai.system_instructions"), None);
}

#[test]
fn a_tool_sends_its_arguments_and_result_and_an_agent_its_prompt_and_answer() {
    let tool = Content::Tool {
        arguments: parsed(r#"{"command":"ls"}"#),
        result: "a.rs".to_string(),
    };
    assert_eq!(
        attributes(&tool, None),
        vec![
            (
                "gen_ai.tool.call.arguments",
                r#"{"command":"ls"}"#.to_string()
            ),
            ("gen_ai.tool.call.result", "a.rs".to_string()),
        ]
    );
    let agent = Content::Agent {
        prompt: "fix it".to_string(),
        answer: "fixed".to_string(),
    };
    let sent = attributes(&agent, None);
    assert_eq!(
        found(&sent, "gen_ai.input.messages").as_deref(),
        Some(r#"[{"role":"user","parts":[{"type":"text","content":"fix it"}]}]"#)
    );
    assert_eq!(
        found(&sent, "gen_ai.output.messages").as_deref(),
        Some(
            r#"[{"role":"assistant","parts":[{"type":"text","content":"fixed"}],"finish_reason":"stop"}]"#
        )
    );
}
