use super::common::{call_input, cut, finished, put, say, seal, sse_data, think};
use super::{Step, fail};
use crate::jv::{Jv, Jx, parse};
use crate::{arr, obj};
use json::Value;
use sdk::{Block, Event, Frame, Image, Kind, Message, Refusal, StopReason, Turn, Usage};

pub const ORIGIN: &str = "Anthropic";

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

pub fn stream_error(error: &Value) -> Refusal {
    let message = error.text("message");
    let kind = error.text("type");
    if kind == "invalid_request_error" && message.contains("prompt is too long") {
        return Refusal::new(Kind::TooLong, message);
    }
    let kind = match kind {
        "authentication_error" | "permission_error" => Kind::Unauthorized,
        "request_too_large" => Kind::TooLong,
        "overloaded_error" | "rate_limit_error" | "api_error" => Kind::Overloaded,
        _ => Kind::Provider,
    };
    Refusal::new(kind, message)
}

fn number(value: &Value) -> Option<u64> {
    value.as_f64().map(|n| n.max(0.0) as u64)
}

fn usage(out: &mut Vec<Event>, given: &Value) {
    if !given.is_object() {
        return;
    }
    let mut read = Usage {
        input: number(given.at("input_tokens")),
        output: number(given.at("output_tokens")),
        cache_read: number(given.at("cache_read_input_tokens")),
        cache_write: number(given.at("cache_creation_input_tokens")),
        searches: number(given.at("server_tool_use").at("web_search_requests")),
        ..Usage::default()
    };
    let writes = given.at("cache_creation");
    if let (Some(short), Some(long)) = (
        number(writes.at("ephemeral_5m_input_tokens")),
        number(writes.at("ephemeral_1h_input_tokens")),
    ) {
        read.cache_writes = Some(sdk::CacheWrites { short, long });
    }
    if read != Usage::default() {
        out.push(Event::Usage(read));
    }
}

fn stop_reason(reason: &str) -> StopReason {
    match reason {
        "tool_use" => StopReason::ToolUse,
        "max_tokens" | "model_context_window_exceeded" => StopReason::MaxTokens,
        "refusal" => StopReason::Refusal,
        "pause_turn" => StopReason::PauseTurn,
        _ => StopReason::EndTurn,
    }
}

enum Open {
    Text,
    Thinking {
        signature: String,
    },
    Tool {
        id: String,
        name: String,
        json: String,
    },
    Other,
    Server {
        block: Value,
        json: String,
    },
}

fn opened(block: &Value) -> Open {
    let kind = if block.is_object() {
        block.text("type")
    } else {
        ""
    };
    match kind {
        "text" => Open::Text,
        "thinking" => Open::Thinking {
            signature: String::new(),
        },
        "tool_use" => Open::Tool {
            id: block.text("id").to_string(),
            name: block.text("name").to_string(),
            json: String::new(),
        },
        "redacted_thinking" => Open::Other,
        _ => Open::Server {
            block: block.clone(),
            json: String::new(),
        },
    }
}

fn delta(open: &mut Open, given: &Value, out: &mut Vec<Event>) {
    let kind = given.text("type");
    match open {
        Open::Text if kind == "text_delta" => say(out, given.text("text")),
        Open::Thinking { .. } if kind == "thinking_delta" => think(out, given.text("thinking")),
        Open::Thinking { signature } if kind == "signature_delta" => {
            signature.push_str(given.text("signature"));
        }
        Open::Server { json, .. } if kind == "input_json_delta" => {
            json.push_str(given.text("partial_json"));
        }
        Open::Tool { name, json, .. } if kind == "input_json_delta" => {
            let piece = given.text("partial_json");
            json.push_str(piece);
            if !piece.is_empty() {
                out.push(Event::ToolInput {
                    name: name.clone(),
                    piece: piece.to_string(),
                });
            }
        }
        _ => {}
    }
}

fn searching(block: &Value, out: &mut Vec<Event>) {
    if block.text("type") == "server_tool_use" && block.text("name") == "web_search" {
        out.push(Event::Searching {
            id: block.text("id").to_string(),
            query: block.at("input").text("query").to_string(),
        });
    } else if block.text("type") == "web_search_tool_result" {
        let found: Vec<String> = block
            .list("content")
            .iter()
            .filter(|each| !each.text("title").is_empty() && !each.text("url").is_empty())
            .map(|each| format!("{}\n{}", each.text("title"), each.text("url")))
            .collect();
        let found = if found.is_empty() {
            block.at("content").text("error_code").to_string()
        } else {
            found.join("\n\n")
        };
        out.push(Event::Searched {
            id: block.text("tool_use_id").to_string(),
            found,
        });
    }
}

fn close(open: Open, out: &mut Vec<Event>) -> Step {
    match open {
        Open::Text => cut(out),
        Open::Thinking { signature } => {
            seal(
                out,
                (!signature.is_empty()).then_some(signature),
                Some(ORIGIN),
            );
            cut(out);
        }
        Open::Tool { id, name, json } => {
            let input = call_input(&name, &json)?;
            put(out, Block::ToolUse { id, name, input });
        }
        Open::Server { mut block, json } => {
            if let Some(input) = parse(&json).filter(|_| block.is_object()) {
                block.set("input", input);
            }
            searching(&block, out);
            put(
                out,
                Block::Native {
                    origin: ORIGIN.to_string(),
                    item: block,
                },
            );
        }
        Open::Other => {}
    }
    Ok(())
}

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    open: Vec<(u64, Open)>,
}

impl Fold {
    fn take(&mut self, index: u64) -> Option<Open> {
        let at = self.open.iter().position(|(known, _)| *known == index)?;
        Some(self.open.remove(at).1)
    }
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let Some(event) = parse(sse_data(frame)).filter(Value::is_object) else {
        return Ok(());
    };
    let index = event.count("index");
    match event.text("type") {
        "message_start" => usage(out, event.at("message").at("usage")),
        "content_block_start" => {
            fold.take(index);
            fold.open.push((index, opened(event.at("content_block"))));
        }
        "content_block_delta" => {
            if let Some((_, open)) = fold.open.iter_mut().find(|(known, _)| *known == index) {
                delta(open, event.at("delta"), out);
            }
        }
        "content_block_stop" => {
            if let Some(open) = fold.take(index) {
                close(open, out)?;
            }
        }
        "message_delta" => {
            if let Some(reason) = event.at("delta").at("stop_reason").as_str() {
                out.push(Event::Stop(stop_reason(reason)));
            }
            usage(out, event.at("usage"));
        }
        "message_stop" => finished(&mut fold.over, out),
        "error" => {
            let error = stream_error(event.at("error"));
            return fail(error.kind, error.message);
        }
        _ => {}
    }
    Ok(())
}

pub fn end() -> Step {
    fail(Kind::Network, "the answer stopped before it was complete")
}

pub fn classify(status: u16, text: &str) -> Refusal {
    let error = parse(text).map(|value| value.at("error").clone());
    if let Some(error) = error.filter(Value::is_object) {
        return stream_error(&error);
    }
    match status {
        401 | 403 => Refusal::new(Kind::Unauthorized, text),
        413 => Refusal::new(Kind::TooLong, text),
        429 | 500..=u16::MAX => Refusal::new(Kind::Overloaded, format!("HTTP {status}")),
        _ => Refusal::new(Kind::Provider, format!("HTTP {status}: {text}")),
    }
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
    use super::super::Wire;
    use super::super::testing::{
        Delta, assistant, both, call, datas, fixture, read_tool, result, run, shot, sse_frames,
        text, thought, turn, user,
    };
    use super::{ORIGIN, body, classify};
    use crate::jv::Jv;
    use sdk::{Block, Kind, StopReason, Turn};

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
    fn a_recorded_answer_folds_into_signed_thinking_text_and_a_call() {
        let folded = both(
            Wire::Messages,
            &sse_frames(fixture("messages_tool_use.sse")),
        );
        assert_eq!(folded.stop, StopReason::ToolUse);
        assert_eq!(
            folded.blocks,
            vec![
                thought("I should read it.", Some("EqQB"), Some(ORIGIN)),
                text("Let me look."),
                call("toolu_1", "Read", r#"{"file_path":"src/main.rs"}"#),
            ]
        );
        assert_eq!(
            folded.deltas,
            vec![
                Delta::Thinking("I should read it.".into()),
                Delta::Text("Let me ".into()),
                Delta::Text("look.".into()),
                Delta::ToolInput("Read".into(), "{\"file_path\": \"src/".into()),
                Delta::ToolInput("Read".into(), "main.rs\"}".into()),
            ]
        );
        let usage = &folded.usage;
        assert_eq!(
            (
                usage.input,
                usage.output,
                usage.cache_read,
                usage.cache_write,
                usage.searches
            ),
            (12, 87, 4000, 0, 0)
        );
    }

    #[test]
    fn a_stream_cut_before_message_stop_is_a_network_error() {
        let frames = sse_frames(fixture("messages_tool_use.sse"));
        let cut = run(Wire::Messages, &frames[..frames.len() - 1]);
        assert_eq!(cut.error.map(|e| e.kind), Some(Kind::Network));
    }

    #[test]
    fn error_events_say_what_kind_of_failure_it_was() {
        let kind = |kind: &str, message: &str| {
            let event =
                format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#);
            run(Wire::Messages, &datas(&[&event])).error.map(|e| e.kind)
        };
        assert_eq!(kind("overloaded_error", "busy"), Some(Kind::Overloaded));
        assert_eq!(
            kind("authentication_error", "bad key"),
            Some(Kind::Unauthorized)
        );
        assert_eq!(
            kind("invalid_request_error", "prompt is too long"),
            Some(Kind::TooLong)
        );
        assert_eq!(
            kind("invalid_request_error", "bad field"),
            Some(Kind::Provider)
        );
    }

    #[test]
    fn a_call_with_broken_json_is_refused_and_names_the_tool() {
        let folded = run(
            Wire::Messages,
            &datas(&[
                r#"{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Read"}}"#,
                r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"a\":"}}"#,
                r#"{"type":"content_block_stop","index":0}"#,
            ]),
        );
        let error = folded
            .error
            .unwrap_or_else(|| sdk::Refusal::new(Kind::Network, ""));
        assert_eq!(error.kind, Kind::Provider);
        assert!(error.message.contains("Read"));
    }

    #[test]
    fn a_block_that_is_not_an_object_is_kept_as_sent() {
        for raw in ["7", "\"text\"", "[1]", "true"] {
            let start =
                format!(r#"{{"type":"content_block_start","index":0,"content_block":{raw}}}"#);
            let folded = run(
                Wire::Messages,
                &datas(&[
                    &start,
                    r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{}"}}"#,
                    r#"{"type":"content_block_stop","index":0}"#,
                    r#"{"type":"message_stop"}"#,
                ]),
            );
            let Some(Block::Native { item, .. }) = folded.blocks.first() else {
                panic!("the block was not kept: {raw}");
            };
            assert_eq!(item.to_json(), raw);
        }
    }

    #[test]
    fn a_server_search_is_kept_whole_and_shown_as_a_search() {
        let folded = both(
            Wire::Messages,
            &datas(&[
                r#"{"type":"message_start","message":{"usage":{"input_tokens":10,"output_tokens":1}}}"#,
                r#"{"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"web_search","input":{}}}"#,
                r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"query\": \"rust 2026\"}"}}"#,
                r#"{"type":"content_block_stop","index":0}"#,
                r#"{"type":"content_block_start","index":1,"content_block":{"type":"web_search_tool_result","tool_use_id":"srvtoolu_1","content":[{"type":"web_search_result","title":"Rust","url":"https://rust-lang.org","encrypted_content":"EqgB"}]}}"#,
                r#"{"type":"content_block_stop","index":1}"#,
                r#"{"type":"message_delta","delta":{"stop_reason":"pause_turn"},"usage":{"output_tokens":5,"server_tool_use":{"web_search_requests":1}}}"#,
                r#"{"type":"message_stop"}"#,
            ]),
        );
        assert_eq!(folded.stop, StopReason::PauseTurn);
        assert_eq!(folded.usage.searches, 1);
        let items: Vec<(&str, &json::Value)> = folded
            .blocks
            .iter()
            .filter_map(|block| match block {
                Block::Native { origin, item } => Some((origin.as_str(), item)),
                _ => None,
            })
            .collect();
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|(origin, _)| *origin == ORIGIN));
        assert_eq!(items[0].1.at("input").text("query"), "rust 2026");
        assert_eq!(
            items[1].1.list("content")[0].text("encrypted_content"),
            "EqgB"
        );
        assert_eq!(
            folded.deltas,
            vec![
                Delta::Searching("srvtoolu_1".into(), "rust 2026".into()),
                Delta::Searched("srvtoolu_1".into(), "Rust\nhttps://rust-lang.org".into()),
            ]
        );
    }

    #[test]
    fn refusals_name_their_kind() {
        let refused = |kind: &str, message: &str| {
            format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"{message}"}}}}"#)
        };
        let found = classify(529, &refused("overloaded_error", "Overloaded"));
        assert_eq!(
            (found.kind, found.message.as_str()),
            (Kind::Overloaded, "Overloaded")
        );
        assert_eq!(
            classify(401, &refused("authentication_error", "invalid x-api-key")).kind,
            Kind::Unauthorized
        );
        assert_eq!(
            classify(413, "big"),
            sdk::Refusal::new(Kind::TooLong, "big")
        );
        assert_eq!(
            classify(503, "down"),
            sdk::Refusal::new(Kind::Overloaded, "HTTP 503")
        );
        assert_eq!(
            classify(400, "nope"),
            sdk::Refusal::new(Kind::Provider, "HTTP 400: nope")
        );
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
            super::super::testing::PIXEL
        );
    }
}
