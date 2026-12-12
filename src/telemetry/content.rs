use json::Value;
use sdk::{Block, Content, Message, Role};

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

fn said(block: &Block) -> Option<String> {
    match block {
        Block::Text(text) | Block::Reminder(text) => Some(text.clone()),
        Block::Image(image) => Some(format!("[image {}]", image.media_type)),
        _ => None,
    }
}

fn thought(blocks: &[Block]) -> Option<String> {
    let thoughts: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::Thinking { text, .. } if !text.is_empty() => Some(text.as_str()),
            _ => None,
        })
        .collect();
    (!thoughts.is_empty()).then(|| thoughts.join("\n\n"))
}

fn tool_call(block: &Block) -> Option<Value> {
    let Block::ToolUse { id, name, input } = block else {
        return None;
    };
    let function = object(vec![
        ("name", text(name)),
        ("arguments", text(&input.to_json())),
    ]);
    Some(object(vec![
        ("id", text(id)),
        ("type", text("function")),
        ("function", function),
    ]))
}

fn assistant(blocks: &[Block]) -> Value {
    let words: Vec<String> = blocks.iter().filter_map(said).collect();
    let mut fields = vec![
        ("role", text("assistant")),
        ("content", text(&words.join("\n\n"))),
    ];
    let calls: Vec<Value> = blocks.iter().filter_map(tool_call).collect();
    if !calls.is_empty() {
        fields.push(("tool_calls", Value::Array(calls)));
    }
    if let Some(thinking) = thought(blocks) {
        fields.push(("reasoning", text(&thinking)));
    }
    object(fields)
}

fn user(blocks: &[Block]) -> Vec<Value> {
    let results = blocks.iter().filter_map(|block| match block {
        Block::ToolResult { id, content, .. } => Some(object(vec![
            ("role", text("tool")),
            ("tool_call_id", text(id)),
            ("content", text(content)),
        ])),
        _ => None,
    });
    let mut turned: Vec<Value> = results.collect();
    let words: Vec<String> = blocks.iter().filter_map(said).collect();
    if !words.is_empty() {
        turned.push(object(vec![
            ("role", text("user")),
            ("content", text(&words.join("\n\n"))),
        ]));
    }
    turned
}

fn conversation(system: &str, messages: &[Message]) -> Value {
    let mut turned = vec![object(vec![
        ("role", text("system")),
        ("content", text(system)),
    ])];
    for message in messages {
        match message.role {
            Role::User => turned.extend(user(&message.blocks)),
            Role::Assistant => turned.push(assistant(&message.blocks)),
        }
    }
    Value::Array(turned)
}

pub fn encoded(content: &Content) -> (String, String) {
    let (input, output) = match content {
        Content::Agent { prompt, answer } => (text(prompt), text(answer)),
        Content::Chat {
            system,
            messages,
            reply,
        } => (conversation(system, messages), assistant(reply)),
        Content::Tool { arguments, result } => (arguments.clone(), text(result)),
    };
    (input.to_json(), output.to_json())
}

#[cfg(test)]
mod tests {
    use super::encoded;
    use json::Value;
    use sdk::{Block, Content, Image, Message, Role};

    fn parsed(text: &str) -> Value {
        json::parse(text).unwrap()
    }

    #[test]
    fn a_chat_becomes_chat_messages_with_the_system_tool_calls_and_results() {
        let call = Block::ToolUse {
            id: "toolu_1".to_string(),
            name: "Read".to_string(),
            input: parsed(r#"{"file_path":"a.rs"}"#),
        };
        let result = Block::ToolResult {
            id: "toolu_1".to_string(),
            content: "fn main() {}".to_string(),
            is_error: false,
            images: None,
        };
        let content = Content::Chat {
            system: "Help.".to_string(),
            messages: vec![
                Message {
                    role: Role::User,
                    blocks: vec![
                        Block::Text("read a.rs".to_string()),
                        Block::Image(Image {
                            media_type: "image/png".to_string(),
                            data: "QUJD".to_string(),
                        }),
                    ],
                },
                Message {
                    role: Role::Assistant,
                    blocks: vec![call],
                },
                Message {
                    role: Role::User,
                    blocks: vec![result],
                },
            ],
            reply: vec![
                Block::Thinking {
                    text: "it is empty".to_string(),
                    payload: None,
                    origin: None,
                },
                Block::Text("It only has main.".to_string()),
            ],
        };
        let (input, output) = encoded(&content);
        assert_eq!(
            input,
            concat!(
                r#"[{"role":"system","content":"Help."},"#,
                r#"{"role":"user","content":"read a.rs\n\n[image image/png]"},"#,
                r#"{"role":"assistant","content":"","tool_calls":[{"id":"toolu_1","type":"function","#,
                r#""function":{"name":"Read","arguments":"{\"file_path\":\"a.rs\"}"}}]},"#,
                r#"{"role":"tool","tool_call_id":"toolu_1","content":"fn main() {}"}]"#
            )
        );
        assert_eq!(
            output,
            r#"{"role":"assistant","content":"It only has main.","reasoning":"it is empty"}"#
        );
        assert!(!input.contains("QUJD"));
    }

    #[test]
    fn a_tool_sends_its_arguments_and_result_and_an_agent_its_prompt_and_answer() {
        let tool = Content::Tool {
            arguments: parsed(r#"{"command":"ls"}"#),
            result: "a.rs".to_string(),
        };
        assert_eq!(
            encoded(&tool),
            (r#"{"command":"ls"}"#.to_string(), r#""a.rs""#.to_string())
        );
        let agent = Content::Agent {
            prompt: "fix it".to_string(),
            answer: "fixed".to_string(),
        };
        assert_eq!(
            encoded(&agent),
            (r#""fix it""#.to_string(), r#""fixed""#.to_string())
        );
    }
}
