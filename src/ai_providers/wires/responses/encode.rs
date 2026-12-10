use super::ORIGIN;
use crate::ai_providers::jv::{Jv, Jx};
use crate::ai_providers::wires::common::{TOOL_SEARCH, data_url, loaded_names};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Image, Message, Role, ToolSpec, Turn};

pub fn tool(spec: &ToolSpec) -> Value {
    obj! {
        "type" => "function",
        "name" => &spec.name,
        "description" => &spec.description,
        "parameters" => spec.schema.clone(),
        "strict" => false,
    }
}

#[derive(Default)]
struct Loaded {
    after: Vec<(String, Vec<Value>)>,
    names: Vec<String>,
}

fn loaded(turn: &Turn) -> Loaded {
    let blocks: Vec<&Block> = turn.messages.iter().flat_map(|m| &m.blocks).collect();
    let searches: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            Block::ToolUse { id, name, .. } if name == TOOL_SEARCH => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut found = Loaded::default();
    for block in blocks {
        let Block::ToolResult {
            id,
            content,
            is_error: false,
            images: None,
        } = block
        else {
            continue;
        };
        if !searches.contains(&id.as_str()) {
            continue;
        }
        let tools = load_tools(turn, content, &mut found.names);
        if !tools.is_empty() {
            found.after.push((id.clone(), tools));
        }
    }
    found
}

fn load_tools(turn: &Turn, content: &str, names: &mut Vec<String>) -> Vec<Value> {
    let mut tools = Vec::new();
    for name in loaded_names(content) {
        let Some(spec) = turn.tools.iter().find(|spec| spec.name == name) else {
            continue;
        };
        if !names.contains(&spec.name) {
            names.push(spec.name.clone());
            tools.push(tool(spec));
        }
    }
    tools
}

fn input_image(image: &Image) -> Value {
    obj! { "type" => "input_image", "image_url" => data_url(&image.media_type, &image.data), "detail" => "auto" }
}

fn error_text(content: &str, is_error: bool) -> String {
    if is_error {
        format!("Error: {content}")
    } else {
        content.to_string()
    }
}

fn items(message: &Message, found: &Loaded) -> Vec<Value> {
    let mut out = Vec::new();
    let mut text = String::new();
    for block in &message.blocks {
        match block {
            Block::Text(piece) => text.push_str(piece),
            Block::Reminder(piece) if text.is_empty() => text.push_str(piece),
            Block::Reminder(piece) => text.push_str(&format!("\n\n{piece}")),
            Block::Thinking {
                origin, payload, ..
            } if origin.as_deref() != Some(ORIGIN) || payload.is_none() => {}
            Block::Native { origin, .. } if origin != ORIGIN => {}
            _ => {
                flush(message.role, &mut text, &mut out);
                out.extend(item(block, found));
            }
        }
    }
    flush(message.role, &mut text, &mut out);
    out
}

fn flush(role: Role, text: &mut String, out: &mut Vec<Value>) {
    if text.is_empty() {
        return;
    }
    let (role, kind) = match role {
        Role::User => ("user", "input_text"),
        Role::Assistant => ("assistant", "output_text"),
    };
    let content = arr![obj! { "type" => kind, "text" => std::mem::take(text) }];
    out.push(obj! { "type" => "message", "role" => role, "content" => content });
}

fn item(block: &Block, found: &Loaded) -> Vec<Value> {
    match block {
        Block::Image(image) => vec![
            obj! { "type" => "message", "role" => "user", "content" => arr![input_image(image)] },
        ],
        Block::Thinking { payload, .. } => vec![
            obj! { "type" => "reasoning", "summary" => Vec::<Value>::new(), "encrypted_content" => payload.clone() },
        ],
        Block::Native { item, .. } => vec![item.clone()],
        Block::ToolUse { id, name, input } => vec![
            obj! { "type" => "function_call", "call_id" => id, "name" => name, "arguments" => input.to_json() },
        ],
        Block::ToolResult {
            id,
            content,
            is_error,
            images,
        } => tool_output(id, content, *is_error, images, found),
        Block::Text(_) | Block::Reminder(_) => Vec::new(),
    }
}

fn tool_output(
    id: &str,
    content: &str,
    is_error: bool,
    images: &Option<Vec<Image>>,
    found: &Loaded,
) -> Vec<Value> {
    let shown = error_text(content, is_error);
    if let Some(images) = images {
        let mut output = vec![obj! { "type" => "input_text", "text" => shown }];
        output.extend(images.iter().map(input_image));
        return vec![
            obj! { "type" => "function_call_output", "call_id" => id, "output" => output },
        ];
    }
    let mut out =
        vec![obj! { "type" => "function_call_output", "call_id" => id, "output" => shown }];
    if let Some((_, tools)) = found.after.iter().find(|(known, _)| known == id) {
        out.push(
            obj! { "type" => "additional_tools", "role" => "developer", "tools" => tools.clone() },
        );
    }
    out
}

pub fn collapsed(effort: &str) -> &str {
    if effort == "low" || effort == "medium" {
        effort
    } else {
        "high"
    }
}

pub fn body(turn: &Turn) -> Value {
    let found = loaded(turn);
    let mut sent = obj! {
        "model" => &turn.model,
        "instructions" => &turn.system,
        "input" => turn.messages.iter().flat_map(|m| items(m, &found)).collect::<Vec<_>>(),
        "reasoning" => obj! { "effort" => collapsed(&turn.effort), "summary" => "auto" },
        "store" => false,
        "stream" => true,
        "include" => arr!["reasoning.encrypted_content"],
    };
    if !turn.tools.is_empty() {
        let tools = turn
            .tools
            .iter()
            .filter(|spec| !found.names.contains(&spec.name))
            .map(tool)
            .collect::<Vec<_>>();
        sent.set("tools", Value::Array(tools));
        sent.set("tool_choice", "auto".jx());
        sent.set("parallel_tool_calls", true.jx());
    }
    sent
}

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::wires::responses::{ORIGIN, body};
    use crate::ai_providers::wires::testing::{
        assistant, call, result, shot, text, thought, turn, user,
    };
    use json::Value;
    use sdk::{Block, ToolSpec, Turn};

    fn read() -> ToolSpec {
        let schema = json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null);
        ToolSpec {
            name: "Read".to_string(),
            description: "Reads".to_string(),
            schema,
        }
    }

    #[test]
    fn the_transcript_is_translated_into_items() {
        let sent = body(&Turn {
            model: "gpt-x".to_string(),
            system: "Be brief.".to_string(),
            effort: "max".to_string(),
            messages: vec![
                user(vec![text("Read a")]),
                assistant(vec![
                    thought("plan", Some("enc"), Some(ORIGIN)),
                    text("Reading."),
                    call("c1", "Read", r#"{"file_path":"a"}"#),
                ]),
                user(vec![result("c1", "gone", true)]),
            ],
            tools: vec![read()],
            ..turn()
        });
        assert_eq!(sent.text("instructions"), "Be brief.");
        assert_eq!(sent.at("store"), &Value::Bool(false));
        assert_eq!(sent.at("reasoning").text("effort"), "high");
        assert_eq!(
            sent.list("tools")[0].at("parameters").text("type"),
            "object"
        );
        let input = sent.list("input");
        assert_eq!(
            input[0].to_json(),
            r#"{"type":"message","role":"user","content":[{"type":"input_text","text":"Read a"}]}"#
        );
        assert_eq!(input[1].text("encrypted_content"), "enc");
        assert_eq!(input[2].list("content")[0].text("type"), "output_text");
        assert_eq!(
            input[3].to_json(),
            r#"{"type":"function_call","call_id":"c1","name":"Read","arguments":"{\"file_path\":\"a\"}"}"#
        );
        assert_eq!(
            input[4].to_json(),
            r#"{"type":"function_call_output","call_id":"c1","output":"Error: gone"}"#
        );
        assert!(sent.get("max_output_tokens").is_none() && sent.get("prompt_cache_key").is_none());
    }

    #[test]
    fn only_its_own_reasoning_and_searches_go_back() {
        let native = |origin: &str, item: &str| Block::Native {
            origin: origin.to_string(),
            item: json::parse(item).unwrap_or(Value::Null),
        };
        let call1 = r#"{"type":"web_search_call","id":"ws_1","status":"completed"}"#;
        let messages = vec![assistant(vec![
            native(ORIGIN, call1),
            native("Anthropic", r#"{"type":"x"}"#),
            text("Found it."),
        ])];
        let sent = body(&Turn { messages, ..turn() });
        assert_eq!(
            sent.at("input").to_json(),
            format!(
                r#"[{call1},{{"type":"message","role":"assistant","content":[{{"type":"output_text","text":"Found it."}}]}}]"#
            )
        );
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
        assert!(reasoned(Some("OWN-ENCRYPTED"), Some(ORIGIN)).contains("OWN-ENCRYPTED"));
        assert!(!reasoned(Some("FOREIGN"), Some("other")).contains("FOREIGN"));
        assert!(!reasoned(Some("UNKNOWN"), None).contains("UNKNOWN"));
    }

    #[test]
    fn an_image_in_a_tool_result_is_sent_visually() {
        let messages = vec![
            user(vec![text("inspect")]),
            assistant(vec![call("r", "Read", "{}")]),
            user(vec![shot("r", "shot")]),
        ];
        let sent = body(&Turn { messages, ..turn() });
        let output = sent
            .list("input")
            .iter()
            .find(|item| item.text("type") == "function_call_output")
            .map(|item| item.at("output").clone())
            .unwrap_or(Value::Null);
        assert_eq!(output.as_list()[1].text("type"), "input_image");
        assert_eq!(
            output.as_list()[1].text("image_url"),
            format!(
                "data:image/png;base64,{}",
                crate::ai_providers::wires::testing::PIXEL
            )
        );
    }

    fn found(names: &[&str]) -> String {
        let tools: Vec<String> = names
            .iter()
            .map(|name| format!(r#"{{"name":"{name}","description":"","parameters":{{}}}}"#))
            .collect();
        format!("Loaded; call them from now on:\n[{}]", tools.join(","))
    }

    fn spec(name: &str) -> ToolSpec {
        ToolSpec {
            name: name.to_string(),
            description: format!("{name} does it"),
            schema: json::parse(r#"{"type":"object"}"#).unwrap_or(Value::Null),
        }
    }

    #[test]
    fn a_tool_a_search_loaded_joins_the_conversation_where_it_was_loaded_and_leaves_the_tools_list()
    {
        let info = "mcp__jira__atlassianUserInfo";
        let sent = body(&Turn {
            model: "gpt-5.6-sol".to_string(),
            messages: vec![
                user(vec![text("who am I")]),
                assistant(vec![
                    call("s1", "ToolSearch", r#"{"query":"x"}"#),
                    call("s2", "ToolSearch", r#"{"query":"y"}"#),
                    call("r1", "Read", "{}"),
                ]),
                user(vec![
                    result("s1", &found(&[info, "mcp__other__gone"]), false),
                    result("s2", &found(&[info]), false),
                    result("r1", &found(&["Read"]), false),
                ]),
            ],
            tools: vec![spec("Read"), spec("ToolSearch"), spec(info)],
            ..turn()
        });
        let names: Vec<&str> = sent
            .list("tools")
            .iter()
            .map(|tool| tool.text("name"))
            .collect();
        assert_eq!(names, vec!["Read", "ToolSearch"]);
        let input = sent.list("input");
        let at = input.iter().position(|item| {
            item.text("call_id") == "s1" && item.text("type") == "function_call_output"
        });
        let added = format!(
            r#"{{"type":"additional_tools","role":"developer","tools":[{{"type":"function","name":"{info}","description":"{info} does it","parameters":{{"type":"object"}},"strict":false}}]}}"#
        );
        assert_eq!(at.map(|at| input[at + 1].to_json()), Some(added));
        assert_eq!(
            input
                .iter()
                .filter(|item| item.text("type") == "additional_tools")
                .count(),
            1
        );
    }

    #[test]
    fn a_tool_whose_search_failed_stays_declared() {
        let messages = vec![
            user(vec![text("go")]),
            assistant(vec![call("s1", "ToolSearch", "{}")]),
            user(vec![result("s1", &found(&["mcp__a__b"]), true)]),
        ];
        let sent = body(&Turn {
            messages,
            tools: vec![spec("ToolSearch"), spec("mcp__a__b")],
            ..turn()
        });
        assert_eq!(sent.list("tools").len(), 2);
        assert!(!sent.at("input").to_json().contains("additional_tools"));
    }
}
