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

fn called(arguments: &str, finish: &str) -> Folded {
    let arguments = Value::String(arguments.to_string()).to_json();
    let chunk = format!(
        r#"{{"choices":[{{"delta":{{"tool_calls":[{{"index":0,"id":"c1","function":{{"name":"Write","arguments":{arguments}}}}}]}},"finish_reason":"{finish}"}}]}}"#
    );
    run(Wire::Chat, &datas(&[&chunk, "[DONE]"]))
}

#[test]
fn a_call_cut_by_the_output_limit_is_dropped_and_the_reply_stops_out_of_room() {
    let folded = called(r#"{"content":"half a fi"#, "length");
    assert_eq!(folded.error, None);
    assert_eq!(folded.stop, StopReason::MaxTokens);
    assert!(folded.blocks.is_empty());
    let whole = called(r#"{"content":"all of it"}"#, "length");
    assert_eq!(whole.stop, StopReason::ToolUse);
    assert_eq!(whole.blocks.len(), 1);
}

#[test]
fn a_broken_call_in_a_reply_that_stopped_normally_is_still_refused() {
    let folded = called(r#"{"content":"half a fi"#, "tool_calls");
    let error = folded.error.map(|error| (error.kind, error.message));
    assert!(matches!(error, Some((Kind::Provider, said)) if said.contains("Write")));
}
