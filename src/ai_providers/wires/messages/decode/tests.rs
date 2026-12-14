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
        let start = format!(r#"{{"type":"content_block_start","index":0,"content_block":{raw}}}"#);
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

const CUT_CALL: [&str; 3] = [
    r#"{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"Write"}}"#,
    r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"content\":\"half a fi"}}"#,
    r#"{"type":"content_block_stop","index":0}"#,
];

#[test]
fn a_call_cut_by_the_output_limit_is_dropped_and_the_reply_stops_out_of_room() {
    let mut frames = CUT_CALL.to_vec();
    frames.push(r#"{"type":"message_delta","delta":{"stop_reason":"max_tokens"}}"#);
    frames.push(r#"{"type":"message_stop"}"#);
    let folded = run(Wire::Messages, &datas(&frames));
    assert_eq!(folded.error, None);
    assert_eq!(folded.stop, StopReason::MaxTokens);
    assert!(folded.blocks.is_empty() && folded.done);
}

#[test]
fn a_broken_call_in_a_reply_that_stopped_normally_is_still_refused() {
    let mut frames = CUT_CALL.to_vec();
    frames.push(r#"{"type":"message_delta","delta":{"stop_reason":"tool_use"}}"#);
    frames.push(r#"{"type":"message_stop"}"#);
    let folded = run(Wire::Messages, &datas(&frames));
    let error = folded.error.map(|error| (error.kind, error.message));
    assert!(matches!(error, Some((Kind::Provider, said)) if said.contains("Write")));
}

#[test]
fn redacted_thinking_is_kept_whole_and_sent_back_as_it_came() {
    let folded = run(
        Wire::Messages,
        &datas(&[
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"redacted_thinking","data":"EmwKAhgBEgy3va3pzix"}}"#,
            r#"{"type":"content_block_stop","index":0}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#,
            r#"{"type":"message_stop"}"#,
        ]),
    );
    let item = r#"{"type":"redacted_thinking","data":"EmwKAhgBEgy3va3pzix"}"#;
    assert!(
        matches!(&folded.blocks[..], [Block::Native { origin, item: kept }] if origin == ORIGIN && kept.to_json() == item),
        "{:?}",
        folded.blocks
    );
}
