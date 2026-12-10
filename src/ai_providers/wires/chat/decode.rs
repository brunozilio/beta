use super::refusal::failed_answer;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{call_input, cut, finished, put, sse_data};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Block, Event, Frame, Kind, StopReason, Usage};

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

#[derive(Default)]
struct Held {
    started: bool,
    held: String,
}

struct PendingCall {
    index: u64,
    id: String,
    name: String,
    arguments: String,
}

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    seed: String,
    in_think: bool,
    held: String,
    thinking: Held,
    text: Held,
    calls: Vec<PendingCall>,
    finish: Option<String>,
}

impl Fold {
    pub fn new(seed: String) -> Self {
        Fold {
            seed,
            ..Fold::default()
        }
    }
}

fn trimmed(held: &mut Held, piece: &str, out: &mut Vec<Event>, thinking: bool) {
    let text = if held.started {
        piece
    } else {
        piece.trim_start()
    };
    if text.is_empty() {
        return;
    }
    held.started = true;
    let text = format!("{}{text}", held.held);
    let kept = text.trim_end();
    let now = kept.to_string();
    held.held = text[kept.len()..].to_string();
    if !now.is_empty() {
        out.push(if thinking {
            Event::Thinking(now)
        } else {
            Event::Text(now)
        });
    }
}

fn emit_text(fold: &mut Fold, text: &str, out: &mut Vec<Event>) {
    if fold.in_think {
        trimmed(&mut fold.thinking, text, out, true);
    } else {
        trimmed(&mut fold.text, text, out, false);
    }
}

pub fn partial_tag(text: &str, tag: &str) -> usize {
    let bytes = text.as_bytes();
    (1..tag.len())
        .rev()
        .find(|n| bytes.len() >= *n && tag.as_bytes().starts_with(&bytes[bytes.len() - n..]))
        .unwrap_or(0)
}

pub fn content(fold: &mut Fold, piece: &str, out: &mut Vec<Event>) {
    let mut rest = format!("{}{piece}", fold.held);
    loop {
        let tag = if fold.in_think { CLOSE } else { OPEN };
        if let Some(at) = rest.find(tag) {
            emit_text(fold, &rest[..at], out);
            fold.in_think = !fold.in_think;
            rest = rest[at + tag.len()..].to_string();
            if !fold.in_think {
                rest = rest.trim_start().to_string();
            }
            continue;
        }
        let keep = partial_tag(&rest, tag);
        emit_text(fold, &rest[..rest.len() - keep], out);
        fold.held = rest[rest.len() - keep..].to_string();
        return;
    }
}

fn call(fold: &mut Fold, given: &Value) {
    let index = given.count("index");
    if fold.calls.last().is_none_or(|last| last.index != index) {
        fold.calls.push(PendingCall {
            index,
            id: String::new(),
            name: String::new(),
            arguments: String::new(),
        });
    }
    let Some(current) = fold.calls.last_mut() else {
        return;
    };
    if !given.text("id").is_empty() {
        current.id = given.text("id").to_string();
    }
    let function = given.at("function");
    if !function.text("name").is_empty() {
        current.name = function.text("name").to_string();
    }
    current.arguments.push_str(function.text("arguments"));
}

fn usage(given: &Value, out: &mut Vec<Event>) {
    let cached = given.at("prompt_tokens_details").count("cached_tokens");
    let prompt = given.count("prompt_tokens");
    out.push(Event::Usage(Usage {
        input: Some(prompt.saturating_sub(cached)),
        output: Some(given.count("completion_tokens")),
        cache_read: Some(cached),
        ..Usage::default()
    }));
}

fn complete(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    let held = std::mem::take(&mut fold.held);
    emit_text(fold, &held, out);
    cut(out);
    let calls = std::mem::take(&mut fold.calls);
    let any = !calls.is_empty();
    for (at, each) in calls.into_iter().enumerate() {
        let id = if each.id.is_empty() {
            format!("call_{}{at}", fold.seed)
        } else {
            each.id
        };
        let input = call_input(&each.name, &each.arguments)?;
        put(
            out,
            Block::ToolUse {
                id,
                name: each.name,
                input,
            },
        );
    }
    let reason = match (any, fold.finish.as_deref()) {
        (true, _) => StopReason::ToolUse,
        (false, Some("length")) => StopReason::MaxTokens,
        _ => StopReason::EndTurn,
    };
    out.push(Event::Stop(reason));
    finished(&mut fold.over, out);
    Ok(())
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let data = sse_data(frame);
    if data.trim() == "[DONE]" {
        return complete(fold, out);
    }
    let Some(chunk) = parse(data).filter(Value::is_object) else {
        return Ok(());
    };
    if chunk.at("error").is_object() {
        return fail(Kind::Provider, failed_answer(chunk.at("error")));
    }
    if chunk.at("usage").is_object() {
        usage(chunk.at("usage"), out);
    }
    let Some(choice) = chunk.list("choices").first() else {
        return Ok(());
    };
    let delta = choice.at("delta");
    let thought = match delta.text("reasoning_content") {
        "" => delta.text("reasoning"),
        found => found,
    };
    if !thought.is_empty() {
        trimmed(&mut fold.thinking, thought, out, true);
    }
    if let Some(piece) = delta.at("content").as_str() {
        content(fold, piece, out);
    }
    for each in delta.list("tool_calls") {
        call(fold, each);
    }
    if let Some(reason) = choice.at("finish_reason").as_str() {
        fold.finish = Some(reason.to_string());
    }
    Ok(())
}

pub fn end(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    if fold.finish.is_none() {
        return fail(Kind::Network, "the answer stopped before it was complete");
    }
    complete(fold, out)
}

#[cfg(test)]
mod tests {
    use super::{Fold, content, partial_tag};
    use crate::ai_providers::wires::Wire;
    use crate::ai_providers::wires::testing::{
        Folded, both, call, datas, fixture, run, sse_frames, text, thought,
    };
    use json::Value;
    use sdk::{Block, Event, Kind, Refusal, StopReason};

    #[test]
    fn thinking_text_and_a_call_fold_from_a_streamed_answer() {
        let folded = both(Wire::Chat, &sse_frames(fixture("chat_tool_use.sse")));
        assert_eq!(folded.stop, StopReason::ToolUse);
        assert_eq!(
            folded.blocks,
            vec![
                thought("Read it first.", None, None),
                text("Let me look."),
                call("call_1", "Read", r#"{"file_path":"src/main.rs"}"#),
            ]
        );
        assert_eq!(
            (folded.said(true).as_str(), folded.said(false).as_str()),
            ("Read it first.", "Let me look.")
        );
        assert_eq!((folded.usage.input, folded.usage.output), (120, 40));
    }

    #[test]
    fn a_recorded_answer_with_reasoning_and_a_call_folds() {
        let folded = both(
            Wire::Chat,
            &sse_frames(fixture("chat_reasoning_tool_call.sse")),
        );
        assert_eq!(folded.stop, StopReason::ToolUse);
        assert_eq!(
            folded.blocks,
            vec![
                thought(
                    "The user is asking me to list the files in the current directory. Let's run the ls command.",
                    None,
                    None
                ),
                call(
                    "6a0e1e76-3e23-43de-b714-0892ec3343a0",
                    "Bash",
                    r#"{"command":"ls -la"}"#
                ),
            ]
        );
        assert_eq!((folded.usage.input, folded.usage.output), (324, 52));
    }

    fn split(pieces: &[&str]) -> (String, String) {
        let lines: Vec<String> = pieces
            .iter()
            .map(|piece| {
                format!(
                    r#"{{"choices":[{{"delta":{{"content":{}}}}}]}}"#,
                    Value::String((*piece).to_string()).to_json()
                )
            })
            .collect();
        let mut refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        refs.push("[DONE]");
        let folded: Folded = run(Wire::Chat, &datas(&refs));
        (folded.kind(true), folded.kind(false))
    }

    #[test]
    fn think_tags_split_wherever_they_break() {
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(split(&["<think>a</think>b"]), pair("a", "b"));
        assert_eq!(split(&["<th", "ink>a</", "think>", "b"]), pair("a", "b"));
        assert_eq!(split(&["no tags < here"]), pair("", "no tags < here"));
        assert_eq!(split(&["ends with <"]), pair("", "ends with <"));
        assert_eq!(partial_tag("olá <th", "<think>"), 3);
        assert_eq!(partial_tag("olá", "<think>"), 0);
        let (mut fold, mut out) = (Fold::default(), Vec::new());
        content(&mut fold, "<think>x", &mut out);
        assert_eq!(out, vec![Event::Thinking("x".to_string())]);
    }

    #[test]
    fn cached_prompt_tokens_count_as_cache_reads_not_input() {
        let usage = r#"{"choices":[],"usage":{"prompt_tokens":1000,"completion_tokens":20,"prompt_tokens_details":{"cached_tokens":800}}}"#;
        let folded = run(Wire::Chat, &datas(&[usage, "[DONE]"]));
        assert_eq!(
            (
                folded.usage.input,
                folded.usage.output,
                folded.usage.cache_read
            ),
            (200, 20, 800)
        );
    }

    #[test]
    fn an_answer_cut_off_by_its_length_says_so_and_one_without_an_end_is_cut() {
        let half = r#"{"choices":[{"index":0,"delta":{"content":"Half"},"finish_reason":null}]}"#;
        let length = r#"{"choices":[{"index":0,"delta":{},"finish_reason":"length"}]}"#;
        let folded = run(Wire::Chat, &datas(&[half, length, "[DONE]"]));
        assert_eq!(
            (folded.stop, folded.blocks),
            (StopReason::MaxTokens, vec![text("Half")])
        );
        assert_eq!(
            run(Wire::Chat, &datas(&[half])).error.map(|e| e.kind),
            Some(Kind::Network)
        );
        let boom = run(Wire::Chat, &datas(&[r#"{"error":{"message":"boom"}}"#])).error;
        assert_eq!(boom, Some(Refusal::new(Kind::Provider, "boom")));
    }

    #[test]
    fn a_call_without_an_id_gets_one() {
        let chunk = r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"Read","arguments":""}}]},"finish_reason":"tool_calls"}]}"#;
        let folded = run(Wire::Chat, &datas(&[chunk]));
        assert!(
            matches!(&folded.blocks[0], Block::ToolUse { id, input, .. } if id.starts_with("call_") && input.to_json() == "{}")
        );
    }
}
