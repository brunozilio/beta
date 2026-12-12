use json::Value;
use sdk::{Block, Content, Message, Role};

const DONE: &str = "stop";

fn object(fields: Vec<(&str, Value)>) -> Value {
    Value::Object(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

fn said(content: &str) -> Value {
    object(vec![("type", text("text")), ("content", text(content))])
}

fn part(block: &Block) -> Option<Value> {
    match block {
        Block::Text(words) | Block::Reminder(words) => Some(said(words)),
        Block::Image(image) => Some(said(&format!("[image {}]", image.media_type))),
        Block::Thinking { text: thought, .. } if !thought.is_empty() => Some(object(vec![
            ("type", text("reasoning")),
            ("content", text(thought)),
        ])),
        Block::ToolUse { id, name, input } => Some(object(vec![
            ("type", text("tool_call")),
            ("id", text(id)),
            ("name", text(name)),
            ("arguments", input.clone()),
        ])),
        Block::ToolResult { id, .. } => Some(object(vec![
            ("type", text("tool_call_response")),
            ("id", text(id)),
        ])),
        Block::Thinking { .. } | Block::Native { .. } => None,
    }
}

fn parts(blocks: &[Block]) -> Value {
    Value::Array(blocks.iter().filter_map(part).collect())
}

fn role(message: &Message) -> &'static str {
    let answers = |block: &Block| matches!(block, Block::ToolResult { .. });
    match message.role {
        Role::Assistant => "assistant",
        Role::User if message.blocks.iter().all(answers) => "tool",
        Role::User => "user",
    }
}

fn message(role: &str, parts: Value) -> Value {
    object(vec![("role", text(role)), ("parts", parts)])
}

fn answer(parts: Value, finish: &str) -> Value {
    object(vec![
        ("role", text("assistant")),
        ("parts", parts),
        ("finish_reason", text(finish)),
    ])
}

fn finish_reason(finish: Option<&str>) -> &str {
    match finish {
        None | Some("end_turn") => DONE,
        Some("tool_use") => "tool_call",
        Some("max_tokens") => "length",
        Some("refusal") => "content_filter",
        Some(other) => other,
    }
}

fn listed(value: Value) -> String {
    Value::Array(vec![value]).to_json()
}

pub fn attributes(content: &Content, finish: Option<&str>) -> Vec<(&'static str, String)> {
    match content {
        Content::Agent {
            prompt,
            answer: said_back,
        } => vec![
            (
                "gen_ai.input.messages",
                listed(message("user", Value::Array(vec![said(prompt)]))),
            ),
            (
                "gen_ai.output.messages",
                listed(answer(Value::Array(vec![said(said_back)]), DONE)),
            ),
        ],
        Content::Chat {
            system,
            messages,
            reply,
        } => {
            let mut sent = Vec::new();
            if let Some(system) = system {
                let instructions = Value::Array(vec![said(system)]);
                sent.push(("gen_ai.system_instructions", instructions.to_json()));
            }
            let each = |each: &Message| message(role(each), parts(&each.blocks));
            let input = Value::Array(messages.iter().map(each).collect());
            sent.push(("gen_ai.input.messages", input.to_json()));
            let output = answer(parts(reply), finish_reason(finish));
            sent.push(("gen_ai.output.messages", listed(output)));
            sent
        }
        Content::Tool { arguments, result } => vec![
            ("gen_ai.tool.call.arguments", arguments.to_json()),
            ("gen_ai.tool.call.result", result.clone()),
        ],
    }
}

#[cfg(test)]
mod tests {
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
}
