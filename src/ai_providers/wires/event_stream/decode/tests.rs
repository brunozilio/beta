use crate::ai_providers::wires::testing::{
    Delta, Folded, binary_fixture, binary_frame, binary_frames, call, streamed, text, thought,
};
use crate::ai_providers::wires::{Fold, Wire};
use sdk::{Frame, Kind, Model, Refusal, State, StopReason};

fn event(kind: &str, payload: &str) -> Vec<u8> {
    binary_frame(
        &[(":message-type", "event"), (":event-type", kind)],
        payload,
    )
}

fn decode(bytes: &[u8], window: Option<u64>) -> Folded {
    let frames = binary_frames(bytes).unwrap_or_default();
    let mut model = Model::new("kiro", "m", "m");
    model.window = window;
    let state = || State::new(Fold::new(Wire::EventStream, Some(&model), String::new()));
    let whole = streamed(state(), &frames, usize::MAX);
    assert_eq!(streamed(state(), &frames, 1), whole);
    whole
}

#[test]
fn a_recorded_stream_is_read_frame_by_frame() {
    let frames = binary_frames(binary_fixture("text.bin")).unwrap_or_default();
    let kinds: Vec<&str> = frames
        .iter()
        .filter_map(|frame| match frame {
            Frame::Binary { headers, .. } => headers
                .iter()
                .find(|(name, _)| name == ":event-type")
                .map(|(_, kind)| kind.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(frames.len(), 9);
    assert_eq!(kinds[0], "initial-response");
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| **kind == "assistantResponseEvent")
            .count(),
        5
    );
    assert_eq!(kinds[kinds.len() - 1], "meteringEvent");
}

#[test]
fn a_cut_or_oversized_message_is_an_error() {
    let bytes = binary_frame(&[(":event-type", "x")], "{}");
    assert!(binary_frames(&bytes[..bytes.len() - 3]).is_err());
    let mut huge = bytes.clone();
    huge[..4].copy_from_slice(&u32::MAX.to_be_bytes());
    assert!(binary_frames(&huge).is_err());
    assert_eq!(binary_frames(&[]), Ok(Vec::new()));
}

#[test]
fn a_recorded_tool_call_becomes_one_tool_use() {
    let folded = decode(binary_fixture("tool_use.bin"), Some(200_000));
    assert!(folded.deltas.is_empty());
    assert_eq!(folded.stop, StopReason::ToolUse);
    assert_eq!(
        folded.blocks,
        vec![call(
            "tooluse_NIBnJChcQFKdtWOli9PNnD",
            "Read",
            r#"{"file_path":"/tmp/a.txt"}"#
        )]
    );
    assert!(folded.usage.input > 4000 && folded.usage.input < 5000);
    assert_eq!(decode(binary_fixture("tool_use.bin"), None).usage.input, 0);
}

#[test]
fn recorded_text_streams_as_it_arrives() {
    let folded = decode(binary_fixture("text.bin"), None);
    assert_eq!(folded.blocks, vec![text("It contains: `pineapple 42`")]);
    assert_eq!(folded.deltas.len(), 5);
    assert_eq!(
        (folded.stop, folded.usage.input, folded.served.as_deref()),
        (StopReason::EndTurn, 0, Some("claude-haiku-4.5"))
    );
}

#[test]
fn the_credits_kiro_meters_are_the_usage_of_the_call() {
    let recorded = decode(binary_fixture("text.bin"), None).usage.credits;
    assert_eq!(recorded, Some(0.00423527416252073));
    let called = decode(binary_fixture("tool_use.bin"), None).usage.credits;
    assert_eq!(called, Some(0.008436525572139305));
    let bytes = [
        event("assistantResponseEvent", r#"{"content":"ok"}"#),
        event("meteringEvent", r#"{"unit":"credit","usage":0.5}"#),
        event("meteringEvent", r#"{"unit":"credit","usage":0.25}"#),
        event("meteringEvent", r#"{"unit":"token","usage":900}"#),
        event("meteringEvent", r#"{"unit":"credit","usage":"lots"}"#),
    ]
    .concat();
    assert_eq!(decode(&bytes, None).usage.credits, Some(0.75));
    let unmetered = event("assistantResponseEvent", r#"{"content":"ok"}"#);
    assert_eq!(decode(&unmetered, None).usage.credits, None);
}

#[test]
fn reasoning_comes_before_the_text_it_led_to() {
    let bytes = [
        event("reasoningContentEvent", r#"{"text":"hm"}"#),
        event("assistantResponseEvent", r#"{"content":"ok"}"#),
    ]
    .concat();
    let folded = decode(&bytes, None);
    assert_eq!(
        folded.deltas,
        vec![Delta::Thinking("hm".into()), Delta::Text("ok".into())]
    );
    assert_eq!(folded.blocks, vec![thought("hm", None, None), text("ok")]);
}

#[test]
fn streamed_reasoning_is_thinking_with_its_signature_and_never_text() {
    let bytes = [
        event("reasoningContentEvent", r#"{"text":"Need the "}"#),
        event("reasoningContentEvent", r#"{"text":"file."}"#),
        event("reasoningContentEvent", r#"{"signature":"sig-1"}"#),
        event(
            "toolUseEvent",
            r#"{"toolUseId":"t1","name":"Read","input":"{}","stop":true}"#,
        ),
        event("metadataEvent", r#"{"stopReason":"TOOL_USE"}"#),
    ]
    .concat();
    let folded = decode(&bytes, None);
    assert_eq!(
        folded.deltas,
        vec![
            Delta::Thinking("Need the ".into()),
            Delta::Thinking("file.".into())
        ]
    );
    assert_eq!(
        folded.blocks,
        vec![
            thought("Need the file.", Some("sig-1"), None),
            call("t1", "Read", "{}")
        ]
    );
    assert_eq!(folded.stop, StopReason::ToolUse);
}

#[test]
fn an_exception_in_the_stream_is_classified_and_an_empty_stream_is_cut() {
    let thrown = binary_frame(
        &[
            (":message-type", "exception"),
            (":exception-type", "ThrottlingException"),
        ],
        r#"{"message":"slow down"}"#,
    );
    assert_eq!(
        decode(&thrown, None).error,
        Some(Refusal::new(Kind::Overloaded, "slow down"))
    );
    assert_eq!(
        decode(&event("initial-response", "{}"), None)
            .error
            .map(|e| e.kind),
        Some(Kind::Network)
    );
}

fn cut_call(stop: &str) -> Folded {
    let mut bytes = event(
        "toolUseEvent",
        r#"{"toolUseId":"t1","name":"Write","input":"{\"content\":\"half a fi"}"#,
    );
    bytes.extend(event(
        "metadataEvent",
        &format!(r#"{{"stopReason":"{stop}"}}"#),
    ));
    decode(&bytes, None)
}

#[test]
fn a_call_cut_by_the_output_limit_is_dropped_and_the_reply_stops_out_of_room() {
    let folded = cut_call("MAX_TOKENS");
    assert_eq!(folded.error, None);
    assert_eq!(folded.stop, StopReason::MaxTokens);
    assert!(folded.blocks.is_empty());
}

#[test]
fn a_broken_call_in_a_reply_that_stopped_normally_is_still_refused() {
    let error = cut_call("TOOL_USE").error;
    assert!(
        matches!(error, Some(Refusal { kind: Kind::Provider, message, .. }) if message.contains("Write"))
    );
}
