use super::{ORIGIN, SKIP_SIGNATURE, level};
use crate::ai_providers::jv::{Jv, Jx};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Role, ToolSpec, Turn};

fn clean(schema: &Value) -> Value {
    match schema {
        Value::Array(items) => Value::Array(items.iter().map(clean).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| !key.starts_with('$'))
                .map(|(key, value)| (key.clone(), clean(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn declaration(tool: &ToolSpec) -> Value {
    let mut schema = match clean(&tool.schema) {
        cleaned if cleaned.is_object() => cleaned,
        _ => Value::Object(Vec::new()),
    };
    schema.set("type", "object".jx());
    let empty = schema
        .at("properties")
        .as_object()
        .is_none_or(<[_]>::is_empty);
    if empty {
        let placeholder = obj! {
            "_placeholder" => obj! { "type" => "boolean", "description" => "Placeholder. Always pass true." },
        };
        schema.set("properties", placeholder);
    }
    obj! { "name" => &tool.name, "description" => &tool.description, "parametersJsonSchema" => schema }
}

fn inline(image: &Image) -> Value {
    obj! { "inlineData" => obj! { "mimeType" => &image.media_type, "data" => &image.data } }
}

fn answer(id: &str, content: &str, is_error: bool, names: &[(String, String)]) -> Value {
    let name = names
        .iter()
        .find(|(known, _)| known == id)
        .map_or("unknown", |(_, name)| name.as_str());
    let response = if is_error {
        obj! { "error" => content }
    } else {
        obj! { "output" => content }
    };
    obj! { "functionResponse" => obj! { "id" => id, "name" => name, "response" => response } }
}

fn user(message: &Message, names: &[(String, String)]) -> Vec<Value> {
    let mut parts = Vec::new();
    for block in &message.blocks {
        match block {
            Block::Text(text) | Block::Reminder(text) if !text.is_empty() => {
                parts.push(obj! { "text" => text });
            }
            Block::Image(image) => parts.push(inline(image)),
            Block::ToolResult {
                id,
                content,
                is_error,
                images,
            } => {
                parts.push(answer(id, content, *is_error, names));
                parts.extend(images.iter().flatten().map(inline));
            }
            _ => {}
        }
    }
    parts
}

fn model(message: &Message) -> Vec<Value> {
    let mut parts = Vec::new();
    let mut pending: Option<String> = None;
    let mut called = false;
    for block in &message.blocks {
        match block {
            Block::Thinking {
                text,
                payload,
                origin,
            } if origin.as_deref() == Some(ORIGIN) => {
                if text.is_empty() {
                    pending = payload.clone();
                } else {
                    let signature = payload.as_deref().unwrap_or(SKIP_SIGNATURE);
                    parts.push(
                        obj! { "thought" => true, "text" => text, "thoughtSignature" => signature },
                    );
                }
            }
            Block::Text(text) if !text.is_empty() => {
                let mut part = obj! { "text" => text };
                if let Some(signature) = pending.take() {
                    part.set("thoughtSignature", signature.jx());
                }
                parts.push(part);
            }
            Block::Native { origin, item } if origin == ORIGIN => parts.push(item.clone()),
            Block::ToolUse { id, name, input } => {
                let call = obj! { "id" => id, "name" => name, "args" => input.clone() };
                let mut part = obj! { "functionCall" => call };
                match pending.take() {
                    Some(signature) => part.set("thoughtSignature", signature.jx()),
                    None if !called => part.set("thoughtSignature", SKIP_SIGNATURE.jx()),
                    None => {}
                }
                called = true;
                parts.push(part);
            }
            _ => {}
        }
    }
    parts
}

fn contents(messages: &[Message]) -> Vec<Value> {
    let names: Vec<(String, String)> = messages
        .iter()
        .flat_map(|message| &message.blocks)
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } => Some((id.clone(), name.clone())),
            _ => None,
        })
        .collect();
    let mut listed: Vec<(&str, Vec<Value>)> = messages
        .iter()
        .map(|message| match message.role {
            Role::User => ("user", user(message, &names)),
            Role::Assistant => ("model", model(message)),
        })
        .filter(|(_, parts)| !parts.is_empty())
        .collect();
    if listed.last().is_none_or(|(role, _)| *role != "user") {
        listed.push(("user", vec![obj! { "text" => "Continue." }]));
    }
    listed
        .into_iter()
        .map(|(role, parts)| obj! { "role" => role, "parts" => parts })
        .collect()
}

pub fn body(turn: &Turn, request_id: &str) -> Value {
    let thinking = obj! { "includeThoughts" => true, "thinkingLevel" => level(&turn.effort) };
    let mut inner = obj! {
        "contents" => contents(&turn.messages),
        "generationConfig" => obj! { "maxOutputTokens" => turn.max_tokens, "thinkingConfig" => thinking },
        "sessionId" => &turn.conversation,
    };
    if !turn.system.trim().is_empty() {
        let instruction =
            obj! { "role" => "user", "parts" => arr![obj! { "text" => &turn.system }] };
        inner.set("systemInstruction", instruction);
    }
    if !turn.tools.is_empty() {
        let declared: Vec<Value> = turn.tools.iter().map(declaration).collect();
        inner.set("tools", arr![obj! { "functionDeclarations" => declared }]);
    }
    obj! { "model" => &turn.model, "project" => "", "requestId" => request_id, "request" => inner }
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::wires::cloud_code::{ORIGIN, SKIP_SIGNATURE, body};
    use crate::ai_providers::wires::testing::{assistant, call, result, text, thought, turn, user};
    use json::Value;
    use sdk::{Block, Image, Message, ToolSpec, Turn};

    fn asked(messages: Vec<Message>, tools: Vec<ToolSpec>) -> Turn {
        Turn {
            model: "gemini-3.8-flash-high".to_string(),
            system: "Be terse.".to_string(),
            messages,
            tools,
            effort: "medium".to_string(),
            max_tokens: 8192,
            ..turn()
        }
    }

    fn read(schema: &str) -> ToolSpec {
        ToolSpec {
            name: "Read".to_string(),
            description: "Reads".to_string(),
            schema: json::parse(schema).unwrap_or(Value::Null),
        }
    }

    const FILE_SCHEMA: &str =
        r#"{"$schema":"x","type":"object","properties":{"file_path":{"type":"string"}}}"#;

    #[test]
    fn a_first_turn_carries_the_system_prompt_the_tools_and_the_envelope() {
        let sent = body(
            &asked(
                vec![user(vec![text("What is in a.txt?")])],
                vec![read(FILE_SCHEMA)],
            ),
            "00000000-0000-4000-8000-000000000009",
        );
        assert_eq!(
            (sent.text("model"), sent.text("project")),
            ("gemini-3.8-flash-high", "")
        );
        assert_eq!(
            sent.text("requestId"),
            "00000000-0000-4000-8000-000000000009"
        );
        let inner = sent.at("request");
        assert_eq!(
            inner.at("systemInstruction").to_json(),
            r#"{"role":"user","parts":[{"text":"Be terse."}]}"#
        );
        assert_eq!(
            inner.at("contents").to_json(),
            r#"[{"role":"user","parts":[{"text":"What is in a.txt?"}]}]"#
        );
        let declared = &inner.at("tools").as_list()[0].list("functionDeclarations")[0];
        let schema = declared.at("parametersJsonSchema").clone();
        assert_eq!(declared.text("name"), "Read");
        assert_eq!(
            schema.at("properties").at("file_path").text("type"),
            "string"
        );
        assert!(schema.get("$schema").is_none());
        assert!(inner.get("toolConfig").is_none());
        assert_eq!(
            inner.at("generationConfig").to_json(),
            r#"{"maxOutputTokens":8192,"thinkingConfig":{"includeThoughts":true,"thinkingLevel":"medium"}}"#
        );
        assert_eq!(
            inner.text("sessionId"),
            "00000000-0000-4000-8000-000000000001"
        );
    }

    #[test]
    fn calls_and_results_are_paired_by_id_and_name() {
        let messages = vec![
            user(vec![text("Read a")]),
            assistant(vec![
                thought("plan", None, Some(ORIGIN)),
                text("Reading."),
                call("t1", "Read", r#"{"file_path":"a"}"#),
                call("t2", "Read", r#"{"file_path":"b"}"#),
            ]),
            user(vec![
                result("t1", "pineapple", false),
                result("t2", "missing", true),
            ]),
        ];
        let sent = body(&asked(messages, vec![read(FILE_SCHEMA)]), "id");
        let contents = sent.at("request").at("contents").as_list().to_vec();
        let skip = SKIP_SIGNATURE;
        let model = format!(
            r#"{{"role":"model","parts":[{{"thought":true,"text":"plan","thoughtSignature":"{skip}"}},{{"text":"Reading."}},{{"functionCall":{{"id":"t1","name":"Read","args":{{"file_path":"a"}}}},"thoughtSignature":"{skip}"}},{{"functionCall":{{"id":"t2","name":"Read","args":{{"file_path":"b"}}}}}}]}}"#
        );
        assert_eq!(contents[1].to_json(), model);
        assert_eq!(
            contents[2].at("parts").to_json(),
            r#"[{"functionResponse":{"id":"t1","name":"Read","response":{"output":"pineapple"}}},{"functionResponse":{"id":"t2","name":"Read","response":{"error":"missing"}}}]"#
        );
    }

    #[test]
    fn a_kept_signature_goes_back_on_the_part_it_came_with_and_foreign_reasoning_stays_out() {
        let kept = asked(
            vec![
                user(vec![text("Read a")]),
                assistant(vec![
                    thought("", Some("sig-1"), Some(ORIGIN)),
                    call("t1", "Read", "{}"),
                ]),
                user(vec![text("go on")]),
            ],
            Vec::new(),
        );
        let parts = body(&kept, "id").at("request").at("contents").as_list()[1]
            .at("parts")
            .to_json();
        assert_eq!(
            parts,
            r#"[{"functionCall":{"id":"t1","name":"Read","args":{}},"thoughtSignature":"sig-1"}]"#
        );
        let foreign = asked(
            vec![
                user(vec![text("hi")]),
                assistant(vec![thought("elsewhere", Some("s"), None), text("hello")]),
            ],
            Vec::new(),
        );
        let contents = body(&foreign, "id").at("request").at("contents").as_list()[1..]
            .iter()
            .map(Value::to_json)
            .collect::<Vec<_>>();
        assert_eq!(
            contents,
            vec![
                r#"{"role":"model","parts":[{"text":"hello"}]}"#,
                r#"{"role":"user","parts":[{"text":"Continue."}]}"#
            ]
        );
    }

    #[test]
    fn a_tool_without_parameters_gets_a_placeholder_and_images_go_inline() {
        let image = Block::Image(Image {
            media_type: "image/png".to_string(),
            data: "aGk=".to_string(),
        });
        let sent = body(
            &asked(
                vec![user(vec![image, text("Color?")])],
                vec![read(r#"{"type":"object"}"#)],
            ),
            "id",
        );
        let inner = sent.at("request");
        let tools = inner.at("tools").to_json();
        assert!(tools.contains(r#""_placeholder":{"type":"boolean""#));
        assert_eq!(
            inner.at("contents").as_list()[0].at("parts").to_json(),
            r#"[{"inlineData":{"mimeType":"image/png","data":"aGk="}},{"text":"Color?"}]"#
        );
    }
}
