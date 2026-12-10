use super::ORIGIN;
use super::refusal::stream_error;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{
    call_input, cut, finished, put, say, seal, sse_data, think,
};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Block, Event, Frame, Kind, StopReason, Usage};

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

#[cfg(test)]
mod tests {
    use crate::ai_providers::jv::Jv;
    use crate::ai_providers::wires::Wire;
    use crate::ai_providers::wires::messages::ORIGIN;
    use crate::ai_providers::wires::testing::{
        Delta, both, call, datas, fixture, run, sse_frames, text, thought,
    };
    use sdk::{Block, Kind, StopReason};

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
}
