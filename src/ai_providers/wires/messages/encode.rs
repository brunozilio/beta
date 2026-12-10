use super::ORIGIN;
use crate::ai_providers::jv::{Jv, Jx};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Turn};

fn image(image: &Image) -> Value {
    obj! {
        "type" => "image",
        "source" => obj! { "type" => "base64", "media_type" => &image.media_type, "data" => &image.data },
    }
}

fn tool_result(id: &str, content: &str, is_error: bool, images: &Option<Vec<Image>>) -> Value {
    let content = match images {
        Some(images) => {
            let mut parts = vec![obj! { "type" => "text", "text" => content }];
            parts.extend(images.iter().map(image));
            Value::Array(parts)
        }
        None => content.jx(),
    };
    obj! { "type" => "tool_result", "tool_use_id" => id, "content" => content, "is_error" => is_error }
}

fn part(block: &Block) -> Value {
    match block {
        Block::Text(text) | Block::Reminder(text) => obj! { "type" => "text", "text" => text },
        Block::Image(found) => image(found),
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => tool_result(id, content, *is_error, images),
        Block::Thinking { text, payload, .. } => {
            obj! { "type" => "thinking", "thinking" => text, "signature" => payload.clone().unwrap_or_default() }
        }
        Block::ToolUse { id, name, input } => {
            obj! { "type" => "tool_use", "id" => id, "name" => name, "input" => input.clone() }
        }
        Block::Native { item, .. } => item.clone(),
    }
}

fn kept(block: &Block) -> bool {
    match block {
        Block::Thinking {
            payload, origin, ..
        } => origin.as_deref() == Some(ORIGIN) && payload.is_some(),
        Block::Native { origin, .. } => origin == ORIGIN,
        _ => true,
    }
}

fn message(message: &Message) -> Option<Value> {
    let content: Vec<Value> = message
        .blocks
        .iter()
        .filter(|b| kept(b))
        .map(part)
        .collect();
    if content.is_empty() {
        return None;
    }
    let role = match message.role {
        sdk::Role::User => "user",
        sdk::Role::Assistant => "assistant",
    };
    Some(obj! { "role" => role, "content" => content })
}

pub fn body(turn: &Turn) -> Value {
    let mut sent = obj! {
        "model" => &turn.model,
        "max_tokens" => turn.max_tokens,
        "stream" => true,
        "thinking" => obj! { "type" => "adaptive", "display" => "summarized" },
        "output_config" => obj! { "effort" => &turn.effort },
        "system" => arr![obj! { "type" => "text", "text" => &turn.system }],
        "messages" => turn.messages.iter().filter_map(message).collect::<Vec<_>>(),
    };
    if !turn.tools.is_empty() {
        let tools = turn.tools.iter().map(|tool| {
            obj! { "name" => &tool.name, "description" => &tool.description, "input_schema" => tool.schema.clone() }
        });
        sent.set("tools", Value::Array(tools.collect()));
    }
    sent
}

pub fn cache_marks(body: &mut Value, mark: Option<&Value>) {
    let Some(mark) = mark else { return };
    body.set("cache_control", mark.clone());
    for key in ["system", "tools"] {
        let last = match body.field_mut(key) {
            Some(Value::Array(list)) => list.last_mut().filter(|last| last.is_object()),
            _ => None,
        };
        if let Some(last) = last {
            last.set("cache_control", mark.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::wires::messages::{ORIGIN, body};
    use crate::ai_providers::wires::testing::{
        assistant, call, read_tool, result, shot, text, thought, turn, user,
    };
    use sdk::{Block, Turn};

    fn asked() -> Turn {
        Turn {
            model: "claude-opus-5-5".to_string(),
            system: "Be brief.".to_string(),
            effort: "xhigh".to_string(),
            messages: vec![
                user(vec![text("Read a")]),
                assistant(vec![
                    thought("plan", Some("sig"), Some(ORIGIN)),
                    call("t1", "Read", r#"{"file_path":"a"}"#),
                ]),
                user(vec![result("t1", "x", false)]),
            ],
            tools: vec![read_tool()],
            ..turn()
        }
    }

    #[test]
    fn the_body_streams_with_adaptive_thinking_and_leaves_caching_to_the_provider() {
        let sent = body(&asked());
        assert_eq!(sent.at("stream"), &json::Value::Bool(true));
        assert_eq!(
            sent.at("thinking").to_json(),
            r#"{"type":"adaptive","display":"summarized"}"#
        );
        assert_eq!(sent.at("output_config").to_json(), r#"{"effort":"xhigh"}"#);
        assert!(sent.get("cache_control").is_none());
        assert_eq!(
            sent.at("system").to_json(),
            r#"[{"type":"text","text":"Be brief."}]"#
        );
        assert_eq!(
            sent.list("tools")[0].at("input_schema").text("type"),
            "object"
        );
        assert!(body(&turn()).get("tools").is_none());
    }

    #[test]
    fn thinking_goes_back_signed_and_tool_results_pair_with_their_calls() {
        let sent = body(&asked());
        let messages = sent.list("messages");
        assert_eq!(
            messages[1].list("content")[0].to_json(),
            r#"{"type":"thinking","thinking":"plan","signature":"sig"}"#
        );
        assert_eq!(messages[1].list("content")[1].text("type"), "tool_use");
        assert_eq!(
            messages[2].list("content")[0].to_json(),
            r#"{"type":"tool_result","tool_use_id":"t1","content":"x","is_error":false}"#
        );
    }

    #[test]
    fn only_its_own_reasoning_and_server_searches_go_back() {
        let reasoned = |payload: Option<&str>, origin: Option<&str>| {
            let messages = vec![
                user(vec![text("q")]),
                assistant(vec![
                    thought("private", payload, origin),
                    text("Visible answer"),
                ]),
                user(vec![text("go")]),
            ];
            body(&Turn { messages, ..turn() }).to_json()
        };
        assert!(reasoned(Some("OWN"), Some(ORIGIN)).contains("OWN"));
        assert!(!reasoned(Some("FOREIGN"), Some("other")).contains("FOREIGN"));
        assert!(!reasoned(Some("UNKNOWN"), None).contains("UNKNOWN"));
        assert!(!reasoned(None, Some(ORIGIN)).contains("private"));
        let mut turn = asked();
        let item = json::parse(r#"{"type":"web_search_tool_result"}"#).unwrap_or(json::Value::Null);
        turn.messages[1].blocks.push(Block::Native {
            origin: ORIGIN.to_string(),
            item: item.clone(),
        });
        turn.messages[1].blocks.push(Block::Native {
            origin: "OpenAi".to_string(),
            item,
        });
        assert_eq!(body(&turn).list("messages")[1].list("content").len(), 3);
    }

    #[test]
    fn an_image_in_a_tool_result_is_sent_visually() {
        let messages = vec![
            user(vec![text("inspect")]),
            assistant(vec![call("r", "Read", "{}")]),
            user(vec![shot("r", "screenshot")]),
        ];
        let sent = body(&Turn { messages, ..turn() });
        let content = sent.list("messages")[2].list("content")[0]
            .list("content")
            .to_vec();
        assert_eq!(
            content[1].at("source").text("data"),
            crate::ai_providers::wires::testing::PIXEL
        );
    }
}
