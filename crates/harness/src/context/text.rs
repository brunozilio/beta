use json::Value;
use sdk::transcript::{message_from, message_json};
use sdk::{Block, Message};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn hash(text: &str) -> u64 {
    let step = |sum: u64, byte: &u8| (sum ^ u64::from(*byte)).wrapping_mul(FNV_PRIME);
    text.as_bytes().iter().fold(FNV_OFFSET, step)
}

pub fn render(messages: &[Message]) -> String {
    let lines: Vec<String> = messages
        .iter()
        .map(|message| message_json(message).to_json())
        .collect();
    format!("{{\"messages\":[\n{}\n]}}\n", lines.join(",\n"))
}

fn checked(block: &Block, at: usize) -> Result<(), String> {
    let missing = match block {
        Block::ToolUse { id, name, .. } if id.is_empty() || name.is_empty() => "an id and a name",
        Block::ToolResult { id, .. } if id.is_empty() => "an id",
        _ => return Ok(()),
    };
    Err(format!(
        "message {} has a tool block without {missing}",
        at + 1
    ))
}

pub fn parse(text: &str) -> Result<Vec<Message>, String> {
    let value = json::parse(text).map_err(|_| "the file is not valid JSON".to_string())?;
    let listed = value
        .get("messages")
        .and_then(Value::as_array)
        .ok_or("the file has no \"messages\" list")?;
    let mut messages = Vec::with_capacity(listed.len());
    for (at, each) in listed.iter().enumerate() {
        let message = message_from(each).map_err(|error| format!("message {}: {error}", at + 1))?;
        for block in &message.blocks {
            checked(block, at)?;
        }
        messages.push(message);
    }
    Ok(messages)
}

#[cfg(test)]
mod tests {
    use super::{hash, parse, render};
    use sdk::{Block, Message, Role};

    fn message(role: Role, blocks: Vec<Block>) -> Message {
        Message { role, blocks }
    }

    #[test]
    fn a_rendered_context_reads_back_as_the_same_messages_one_per_line() {
        let messages = vec![
            message(Role::User, vec![Block::Text("read big.txt".to_string())]),
            message(
                Role::Assistant,
                vec![Block::ToolUse {
                    id: "c1".to_string(),
                    name: "read_file".to_string(),
                    input: json::parse(r#"{"path":"big.txt"}"#).unwrap(),
                }],
            ),
        ];
        let text = render(&messages);
        assert_eq!(text.lines().count(), 4);
        assert_eq!(parse(&text).unwrap(), messages);
        assert_eq!(parse(&render(&[])).unwrap(), Vec::new());
    }

    #[test]
    fn a_broken_file_says_what_is_wrong_without_echoing_it() {
        assert_eq!(
            parse("{oops secret").unwrap_err(),
            "the file is not valid JSON"
        );
        assert!(
            parse(r#"{"turns":[]}"#)
                .unwrap_err()
                .contains("\"messages\"")
        );
        let role = parse(r#"{"messages":[{"role":"system","blocks":[]}]}"#);
        assert!(role.unwrap_err().starts_with("message 1: "));
        let block = parse(r#"{"messages":[{"role":"user","blocks":[{"type":"video"}]}]}"#);
        assert!(block.unwrap_err().contains("video"));
        let unnamed = r#"{"messages":[{"role":"assistant","blocks":[{"type":"tool_use","id":"","name":"bash"}]}]}"#;
        assert!(parse(unnamed).unwrap_err().contains("without an id"));
    }

    #[test]
    fn the_hash_changes_with_any_byte_and_stays_for_the_same_text() {
        assert_eq!(hash("abc"), hash("abc"));
        assert_ne!(hash("abc"), hash("abd"));
        assert_ne!(hash(""), hash(" "));
    }
}
