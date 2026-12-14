use crate::ai_providers::wires::Wire;
use crate::ai_providers::wires::responses::ORIGIN;
use crate::ai_providers::wires::testing::{
    Delta, both, call, datas, fixture, run, sse_frames, text, thought,
};
use sdk::{Block, Kind, StopReason};

#[test]
fn a_recorded_answer_folds_into_reasoning_text_and_a_call() {
    let folded = both(
        Wire::Responses,
        &sse_frames(fixture("responses_tool_use.sse")),
    );
    assert_eq!(folded.stop, StopReason::ToolUse);
    assert_eq!(
        folded.blocks,
        vec![
            thought("Look first.", Some("gAAAA"), Some(ORIGIN)),
            text("Let me look."),
            call("call_1", "Read", r#"{"file_path":"src/main.rs"}"#),
        ]
    );
    assert_eq!(
        folded.deltas,
        vec![
            Delta::Thinking("Look first.".into()),
            Delta::Text("Let me ".into()),
            Delta::Text("look.".into()),
            Delta::ToolInput("Read".into(), r#"{"file_path":"src/main.rs"}"#.into()),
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
fn an_answer_cut_before_completion_is_a_network_error() {
    let frames = sse_frames(fixture("responses_tool_use.sse"));
    assert_eq!(
        run(Wire::Responses, &frames[..frames.len() - 1])
            .error
            .map(|e| e.kind),
        Some(Kind::Network)
    );
}

#[test]
fn text_only_given_at_completion_is_still_shown() {
    let done = r#"{"type":"response.completed","response":{"status":"completed","output":[{"id":"m","type":"message","content":[{"type":"output_text","text":"Done."}]}]}}"#;
    let folded = run(Wire::Responses, &datas(&[done]));
    assert_eq!(folded.blocks, vec![text("Done.")]);
    assert_eq!(folded.deltas, vec![Delta::Text("Done.".into())]);
}

#[test]
fn a_cut_off_answer_stops_at_max_tokens() {
    let folded = run(
        Wire::Responses,
        &datas(&[
            r#"{"type":"response.output_text.delta","delta":"Half"}"#,
            r#"{"type":"response.incomplete","response":{"usage":{"input_tokens":5,"output_tokens":9}}}"#,
        ]),
    );
    assert_eq!(
        (folded.stop, folded.blocks),
        (StopReason::MaxTokens, vec![text("Half")])
    );
}

#[test]
fn done_only_events_and_the_final_output_fold_without_duplicates() {
    let folded = run(
        Wire::Responses,
        &datas(&[
            r#"{"type":"response.output_text.done","text":"done-only"}"#,
            r#"{"type":"response.done","response":{"output":[],"usage":{"input_tokens":12,"output_tokens":2}}}"#,
        ]),
    );
    assert_eq!(
        (folded.deltas, folded.blocks),
        (
            vec![Delta::Text("done-only".into())],
            vec![text("done-only")]
        )
    );
    let item =
        r#"{"id":"fc1","type":"function_call","call_id":"call1","name":"Read","arguments":"{}"}"#;
    let once = format!(r#"{{"type":"response.output_item.done","item":{item}}}"#);
    let twice =
        format!(r#"{{"type":"response.completed","response":{{"output":[{item}],"usage":{{}}}}}}"#);
    let folded = run(Wire::Responses, &datas(&[&once, &twice]));
    let calls = folded
        .blocks
        .iter()
        .filter(|block| matches!(block, Block::ToolUse { .. }))
        .count();
    assert_eq!(calls, 1);
}

#[test]
fn reasoning_summaries_stream_apart_as_they_are_kept() {
    let folded = run(
        Wire::Responses,
        &datas(&[
            r#"{"type":"response.reasoning_summary_part.added","summary_index":0}"#,
            r#"{"type":"response.reasoning_summary_text.delta","summary_index":0,"delta":"**Plan**"}"#,
            r#"{"type":"response.reasoning_summary_part.added","summary_index":1}"#,
            r#"{"type":"response.reasoning_summary_text.delta","summary_index":1,"delta":"**Design**"}"#,
        ]),
    );
    assert_eq!(folded.said(true), "**Plan**\n\n**Design**");
}

fn cut_call(status: &str, end: &str) -> crate::ai_providers::wires::testing::Folded {
    let item = format!(
        r#"{{"type":"response.output_item.done","item":{{"type":"function_call","status":"{status}","call_id":"c1","name":"Write","arguments":"{{\"content\":\"half a fi"}}}}"#
    );
    run(Wire::Responses, &datas(&[&item, end]))
}

#[test]
fn a_call_cut_by_the_output_limit_is_dropped_and_the_reply_stops_out_of_room() {
    let folded = cut_call(
        "incomplete",
        r#"{"type":"response.incomplete","response":{"usage":{"input_tokens":5,"output_tokens":9}}}"#,
    );
    assert_eq!(folded.error, None);
    assert_eq!(folded.stop, StopReason::MaxTokens);
    assert!(folded.blocks.is_empty());
}

#[test]
fn a_broken_call_the_provider_calls_complete_is_still_refused() {
    let folded = cut_call(
        "completed",
        r#"{"type":"response.completed","response":{}}"#,
    );
    let error = folded.error.map(|error| (error.kind, error.message));
    assert!(matches!(error, Some((Kind::Provider, said)) if said.contains("Write")));
}
