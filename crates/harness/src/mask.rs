use crate::compact::{estimate, head};
use sdk::{Block, Message, Role};

const KEEP_TURNS: usize = 5;
const SMALL_BYTES: usize = 300;
const ERROR_BYTES: usize = 200;
const KEPT_TOOLS: [&str; 3] = ["agent", "send_message", "advisor"];

pub struct Plan<'a> {
    pub used: u64,
    pub from: u64,
    pub gain: u64,
    pub hidden: &'a str,
}

pub fn mask(messages: &mut [Message], plan: &Plan) -> u64 {
    if plan.used < plan.from {
        return 0;
    }
    let Some(cut) = cut(messages) else {
        return 0;
    };
    let names = names(&messages[..cut]);
    let mut older = messages[..cut].to_vec();
    for block in older.iter_mut().flat_map(|message| &mut message.blocks) {
        if let Some(masked) = hidden(block, &names, plan.hidden) {
            *block = masked;
        }
    }
    let freed = estimate(&messages[..cut]).saturating_sub(estimate(&older));
    if freed == 0 || freed < plan.gain {
        return 0;
    }
    messages[..cut].clone_from_slice(&older);
    freed
}

fn cut(messages: &[Message]) -> Option<usize> {
    let replies = messages.iter().enumerate().rev();
    let mut replies = replies.filter(|(_, message)| message.role == Role::Assistant);
    replies.nth(KEEP_TURNS - 1).map(|(at, _)| at)
}

fn names(messages: &[Message]) -> Vec<(&str, &str)> {
    let blocks = messages.iter().flat_map(|message| &message.blocks);
    blocks
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } => Some((id.as_str(), name.as_str())),
            _ => None,
        })
        .collect()
}

fn hidden(block: &Block, names: &[(&str, &str)], text: &str) -> Option<Block> {
    let Block::ToolResult {
        id,
        content,
        is_error,
        images,
    } = block
    else {
        return None;
    };
    let name = names
        .iter()
        .find(|(call, _)| call == id)
        .map_or("a tool", |(_, name)| name);
    let pictures = images.as_ref().map_or(0, Vec::len);
    if KEPT_TOOLS.contains(&name) || (content.len() <= SMALL_BYTES && pictures == 0) {
        return None;
    }
    let content = if *is_error {
        head(content, ERROR_BYTES)
    } else {
        placeholder(name, content.chars().count(), pictures, text)
    };
    Some(Block::ToolResult {
        id: id.clone(),
        content,
        is_error: *is_error,
        images: None,
    })
}

fn placeholder(name: &str, chars: usize, pictures: usize, text: &str) -> String {
    let images = match pictures {
        0 => String::new(),
        1 => " and 1 image".to_string(),
        many => format!(" and {many} images"),
    };
    format!("[output of {name}: {chars} chars{images}; {text}]")
}

#[cfg(test)]
mod tests {
    use super::{Plan, mask};
    use json::Value;
    use sdk::{Block, Image, Message, Role};

    const BIG: usize = 2_000;

    fn plan(used: u64) -> Plan<'static> {
        Plan {
            used,
            from: 500,
            gain: 100,
            hidden: "hidden text",
        }
    }

    fn user(text: &str) -> Message {
        Message {
            role: Role::User,
            blocks: vec![Block::Text(text.to_string())],
        }
    }

    fn answer(text: &str) -> Message {
        Message {
            role: Role::Assistant,
            blocks: vec![
                Block::Thinking {
                    text: format!("thinking about {text}"),
                    payload: None,
                    origin: None,
                },
                Block::Text(text.to_string()),
            ],
        }
    }

    fn call(id: &str, name: &str) -> Message {
        Message {
            role: Role::Assistant,
            blocks: vec![Block::ToolUse {
                id: id.to_string(),
                name: name.to_string(),
                input: Value::Object(Vec::new()),
            }],
        }
    }

    fn result(id: &str, content: &str, is_error: bool) -> Message {
        Message {
            role: Role::User,
            blocks: vec![Block::ToolResult {
                id: id.to_string(),
                content: content.to_string(),
                is_error,
                images: None,
            }],
        }
    }

    fn content(message: &Message) -> (&str, bool) {
        match &message.blocks[0] {
            Block::ToolResult {
                content, is_error, ..
            } => (content, *is_error),
            _ => ("", false),
        }
    }

    fn recent() -> Vec<Message> {
        (0..5)
            .map(|turn| answer(&format!("reply {turn}")))
            .collect()
    }

    fn conversation(older: Vec<Message>) -> Vec<Message> {
        let mut messages = vec![user("start")];
        messages.extend(older);
        messages.extend(recent());
        messages
    }

    #[test]
    fn old_outputs_become_placeholders_and_keep_their_call_and_pairing() {
        let mut messages = conversation(vec![
            call("c1", "read"),
            result("c1", &"x".repeat(BIG), false),
        ]);
        let before = messages.clone();
        let freed = mask(&mut messages, &plan(600));
        assert!(freed > 400, "{freed}");
        assert_eq!(messages[1], before[1]);
        assert_eq!(
            content(&messages[2]),
            ("[output of read: 2000 chars; hidden text]", false)
        );
        assert!(matches!(&messages[2].blocks[0], Block::ToolResult { id, .. } if id == "c1"));
        assert_eq!(messages[3..], before[3..]);
    }

    #[test]
    fn the_last_five_replies_keep_their_outputs() {
        let mut messages = vec![user("start")];
        for turn in 0..6 {
            let id = format!("c{turn}");
            messages.push(call(&id, "read"));
            messages.push(result(&id, &"x".repeat(BIG), false));
        }
        mask(&mut messages, &plan(600));
        assert!(content(&messages[2]).0.starts_with("[output of read"));
        for at in [4, 6, 8, 10, 12] {
            assert_eq!(content(&messages[at]).0.len(), BIG);
        }
    }

    #[test]
    fn a_subagent_report_and_short_outputs_stay_and_errors_stay_short() {
        let mut messages = conversation(vec![
            call("a", "agent"),
            result("a", &"r".repeat(BIG), false),
            call("s", "look"),
            result("s", "small", false),
            call("e", "bash"),
            result("e", &"e".repeat(BIG), true),
            call("f", "read"),
            result("f", &"f".repeat(BIG), false),
        ]);
        mask(&mut messages, &plan(600));
        assert_eq!(content(&messages[2]).0.len(), BIG);
        assert_eq!(content(&messages[4]), ("small", false));
        let (failed, is_error) = content(&messages[6]);
        assert!(is_error);
        assert!(failed.starts_with(&"e".repeat(200)) && failed.contains("1800 more bytes"));
        assert!(content(&messages[8]).0.starts_with("[output of read"));
    }

    #[test]
    fn nothing_is_hidden_below_the_threshold_or_for_a_small_gain() {
        let older = vec![call("c1", "read"), result("c1", &"x".repeat(BIG), false)];
        let mut messages = conversation(older);
        let before = messages.clone();
        assert_eq!(mask(&mut messages, &plan(499)), 0);
        let costly = Plan {
            gain: 10_000,
            ..plan(600)
        };
        assert_eq!(mask(&mut messages, &costly), 0);
        assert_eq!(messages, before);
    }

    #[test]
    fn masking_twice_changes_nothing_more() {
        let older = vec![call("c1", "read"), result("c1", &"x".repeat(BIG), false)];
        let mut messages = conversation(older);
        mask(&mut messages, &plan(600));
        let once = messages.clone();
        let zero = Plan {
            gain: 0,
            ..plan(600)
        };
        assert_eq!(mask(&mut messages, &zero), 0);
        assert_eq!(messages, once);
    }

    #[test]
    fn images_in_an_old_output_are_dropped_and_counted() {
        let mut messages = conversation(vec![call("c1", "screenshot"), result("c1", "", false)]);
        if let Block::ToolResult { images, .. } = &mut messages[2].blocks[0] {
            let shot = Image {
                media_type: "image/png".to_string(),
                data: "AAAA".to_string(),
            };
            *images = Some(vec![shot.clone(), shot]);
        }
        mask(&mut messages, &plan(600));
        assert_eq!(
            content(&messages[2]).0,
            "[output of screenshot: 0 chars and 2 images; hidden text]"
        );
        assert!(matches!(
            &messages[2].blocks[0],
            Block::ToolResult { images: None, .. }
        ));
    }
}
