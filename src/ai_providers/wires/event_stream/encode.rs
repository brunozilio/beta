use crate::ai_providers::jv::{Jv, Jx};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Role, Turn};

fn result(id: &str, content: &str, is_error: bool) -> Value {
    let status = if is_error { "error" } else { "success" };
    obj! { "toolUseId" => id, "content" => arr![obj! { "text" => content }], "status" => status }
}

fn image_value(image: &Image) -> Value {
    let format = image
        .media_type
        .strip_prefix("image/")
        .unwrap_or(&image.media_type);
    let format = if format == "jpg" { "jpeg" } else { format };
    obj! { "format" => format, "source" => obj! { "bytes" => &image.data } }
}

fn user(model: &str, content: &str, images: Vec<Value>, results: Vec<Value>) -> Value {
    let mut input = obj! { "content" => content, "modelId" => model };
    if !images.is_empty() {
        input.set("images", Value::Array(images));
    }
    if !results.is_empty() {
        input.set("userInputMessageContext", obj! { "toolResults" => results });
    }
    obj! { "userInputMessage" => input }
}

fn message(message: &Message, model: &str) -> Value {
    let mut texts: Vec<&str> = Vec::new();
    let (mut images, mut results, mut calls) = (Vec::new(), Vec::new(), Vec::new());
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Reminder(text) => texts.push(text),
            Block::Image(image) => images.push(image_value(image)),
            Block::ToolResult {
                id,
                content,
                is_error,
                images: found,
            } => {
                results.push(result(id, content, *is_error));
                images.extend(found.iter().flatten().map(image_value));
            }
            Block::ToolUse { id, name, input } => {
                calls.push(obj! { "toolUseId" => id, "name" => name, "input" => input.clone() });
            }
            _ => {}
        }
    }
    let content = texts.join("\n\n");
    if message.role == Role::User {
        return user(model, &content, images, results);
    }
    let mut reply = obj! { "content" => content };
    if !calls.is_empty() {
        reply.set("toolUses", Value::Array(calls));
    }
    obj! { "assistantResponseMessage" => reply }
}

fn open_with_system(messages: &mut [Value], system: &str) {
    let first = messages
        .iter_mut()
        .find_map(|each| each.field_mut("userInputMessage"));
    let Some(first) = first else { return };
    let text = first.text("content").to_string();
    let joined = if text.is_empty() {
        system.to_string()
    } else {
        format!("{system}\n\n{text}")
    };
    first.set("content", joined.jx());
}

fn with_tools(current: &mut Value, turn: &Turn) {
    let Some(input) = current.field_mut("userInputMessage") else {
        return;
    };
    if input.field_mut("userInputMessageContext").is_none() {
        input.set("userInputMessageContext", Value::Object(Vec::new()));
    }
    let tools = turn.tools.iter().map(|tool| {
        let schema = obj! { "json" => tool.schema.clone() };
        obj! { "toolSpecification" => obj! { "name" => &tool.name, "description" => &tool.description, "inputSchema" => schema } }
    });
    if let Some(context) = input.field_mut("userInputMessageContext") {
        context.set("tools", Value::Array(tools.collect()));
    }
}

pub fn body(turn: &Turn) -> Value {
    let mut messages: Vec<Value> = turn
        .messages
        .iter()
        .map(|each| message(each, &turn.model))
        .collect();
    if turn
        .messages
        .last()
        .is_none_or(|last| last.role != Role::User)
    {
        messages.push(user(&turn.model, "Continue.", Vec::new(), Vec::new()));
    }
    open_with_system(&mut messages, &turn.system);
    let mut current = messages.pop().unwrap_or(Value::Object(Vec::new()));
    if !turn.tools.is_empty() {
        with_tools(&mut current, turn);
    }
    let mut state = obj! { "chatTriggerType" => "MANUAL", "conversationId" => &turn.conversation, "currentMessage" => current };
    if !messages.is_empty() {
        state.set("history", Value::Array(messages));
    }
    obj! { "conversationState" => state, "output_config" => obj! { "effort" => &turn.effort } }
}

#[cfg(test)]
mod tests {
    use super::body;
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::wires::testing::{
        assistant, call, read_tool, result, text, thought, turn, user,
    };
    use sdk::{Block, Image, Turn};

    fn asked(messages: Vec<sdk::Message>) -> Turn {
        Turn {
            model: "claude-haiku-4.5".to_string(),
            system: "Be terse.".to_string(),
            messages,
            tools: vec![read_tool()],
            ..turn()
        }
    }

    #[test]
    fn a_first_turn_opens_with_the_system_prompt_and_offers_the_tools() {
        let sent = body(&asked(vec![user(vec![text("What is in a.txt?")])]));
        let state = sent.at("conversationState");
        let current = state.at("currentMessage").at("userInputMessage");
        assert_eq!(current.text("content"), "Be terse.\n\nWhat is in a.txt?");
        assert_eq!(
            (current.text("modelId"), state.text("chatTriggerType")),
            ("claude-haiku-4.5", "MANUAL")
        );
        assert!(state.get("history").is_none());
        let tool = &current.at("userInputMessageContext").list("tools")[0];
        assert_eq!(
            tool.at("toolSpecification")
                .at("inputSchema")
                .at("json")
                .text("type"),
            "object"
        );
    }

    #[test]
    fn tool_calls_go_to_the_history_and_their_results_to_the_current_message() {
        let sent = body(&asked(vec![
            user(vec![text("Read a")]),
            assistant(vec![
                thought("plan", None, None),
                text("Reading."),
                call("t1", "Read", r#"{"file_path":"a"}"#),
            ]),
            user(vec![result("t1", "pineapple", true)]),
        ]));
        let state = sent.at("conversationState");
        let history = state.list("history");
        assert_eq!(
            history[0].at("userInputMessage").text("content"),
            "Be terse.\n\nRead a"
        );
        assert_eq!(
            history[1].at("assistantResponseMessage").to_json(),
            r#"{"content":"Reading.","toolUses":[{"toolUseId":"t1","name":"Read","input":{"file_path":"a"}}]}"#
        );
        let current = state.at("currentMessage").at("userInputMessage");
        assert_eq!(current.text("content"), "");
        assert_eq!(
            current
                .at("userInputMessageContext")
                .at("toolResults")
                .to_json(),
            r#"[{"toolUseId":"t1","content":[{"text":"pineapple"}],"status":"error"}]"#
        );
        assert!(
            current
                .at("userInputMessageContext")
                .at("tools")
                .as_array()
                .is_some()
        );
    }

    #[test]
    fn the_conversation_id_the_effort_and_images_travel_with_the_turn() {
        let image = Block::Image(Image {
            media_type: "image/png".to_string(),
            data: "aGk=".to_string(),
        });
        let turn = Turn {
            effort: "xhigh".to_string(),
            ..asked(vec![user(vec![image, text("Color?")])])
        };
        let sent = body(&turn);
        assert_eq!(
            sent.at("conversationState").text("conversationId"),
            "00000000-0000-4000-8000-000000000001"
        );
        assert_eq!(sent.at("output_config").to_json(), r#"{"effort":"xhigh"}"#);
        let images = sent
            .at("conversationState")
            .at("currentMessage")
            .at("userInputMessage")
            .at("images")
            .to_json();
        assert_eq!(images, r#"[{"format":"png","source":{"bytes":"aGk="}}]"#);
    }
}
