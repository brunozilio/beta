use crate::ai_providers::wires::Wire;
use crate::ai_providers::wires::cloud_code::{ORIGIN, classify};
use crate::ai_providers::wires::testing::{Delta, both, call, datas, run, text, thought};
use sdk::{Frame, Kind, Refusal, StopReason};

fn wrapped(parts: &str, finish: Option<&str>) -> Frame {
    let finish = finish.map_or(String::new(), |reason| {
        format!(r#","finishReason":"{reason}""#)
    });
    let data = format!(
        r#"{{"response":{{"candidates":[{{"content":{{"role":"model","parts":{parts}}}{finish}}}],"modelVersion":"gemini-3.8-flash","responseId":"r1"}}}}"#
    );
    Frame::Sse {
        event: String::new(),
        data,
    }
}

#[test]
fn thoughts_then_text_stream_as_they_arrive() {
    let last = r#"{"response":{"candidates":[{"content":{"parts":[{"text":"42."}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":120,"cachedContentTokenCount":20,"candidatesTokenCount":7,"thoughtsTokenCount":3}}}"#;
    let mut frames = vec![
        wrapped(r#"[{"thought":true,"text":"hm"}]"#, None),
        wrapped(r#"[{"text":"It is "}]"#, None),
    ];
    frames.extend(datas(&[last]));
    let folded = both(Wire::CloudCode, &frames);
    assert_eq!(
        folded.deltas,
        vec![
            Delta::Thinking("hm".into()),
            Delta::Text("It is ".into()),
            Delta::Text("42.".into())
        ]
    );
    assert_eq!(folded.stop, StopReason::EndTurn);
    assert_eq!(
        folded.blocks,
        vec![thought("hm", None, Some(ORIGIN)), text("It is 42.")]
    );
    let usage = &folded.usage;
    assert_eq!(
        (
            usage.input,
            usage.output,
            usage.cache_read,
            usage.cache_write
        ),
        (100, 10, 20, 0)
    );
    assert_eq!(folded.served.as_deref(), Some("gemini-3.8-flash"));
}

#[test]
fn a_signed_call_keeps_its_signature_just_before_it() {
    let parts = r#"[{"functionCall":{"name":"Read","args":{"file_path":"a"}},"thoughtSignature":"sig-1"},{"functionCall":{"id":"own","name":"Read","args":{"file_path":"b"}}}]"#;
    let folded = both(Wire::CloudCode, &[wrapped(parts, Some("STOP"))]);
    assert_eq!(folded.stop, StopReason::ToolUse);
    assert_eq!(
        folded.blocks,
        vec![
            thought("", Some("sig-1"), Some(ORIGIN)),
            call("call_r1_1", "Read", r#"{"file_path":"a"}"#),
            call("own", "Read", r#"{"file_path":"b"}"#),
        ]
    );
    assert_eq!(
        folded.deltas[0],
        Delta::ToolInput("Read".into(), r#"{"file_path":"a"}"#.into())
    );
}

#[test]
fn signed_thinking_that_arrives_in_pieces_stays_one_block() {
    let folded = both(
        Wire::CloudCode,
        &[
            wrapped(r#"[{"thought":true,"text":"plan"}]"#, None),
            wrapped(
                r#"[{"thought":true,"text":"","thoughtSignature":"other-sig"},{"text":"Done."}]"#,
                Some("STOP"),
            ),
        ],
    );
    assert_eq!(
        folded.blocks,
        vec![
            thought("plan", Some("other-sig"), Some(ORIGIN)),
            text("Done.")
        ]
    );
}

#[test]
fn a_stream_cut_before_its_finish_is_a_network_failure() {
    let folded = run(Wire::CloudCode, &[wrapped(r#"[{"text":"half"}]"#, None)]);
    assert_eq!(folded.error.map(|e| e.kind), Some(Kind::Network));
}

#[test]
fn stops_and_errors_are_classified() {
    assert_eq!(
        run(
            Wire::CloudCode,
            &[wrapped(r#"[{"text":"a"}]"#, Some("MAX_TOKENS"))]
        )
        .stop,
        StopReason::MaxTokens
    );
    assert_eq!(
        run(Wire::CloudCode, &[wrapped("[]", Some("SAFETY"))]).stop,
        StopReason::Refusal
    );
    let malformed = run(
        Wire::CloudCode,
        &[wrapped("[]", Some("MALFORMED_FUNCTION_CALL"))],
    );
    assert_eq!(malformed.error.map(|e| e.kind), Some(Kind::Provider));
    let busy = r#"{"error":{"code":429,"message":"quota","status":"RESOURCE_EXHAUSTED"}}"#;
    assert_eq!(
        run(Wire::CloudCode, &datas(&[busy])).error,
        Some(Refusal::new(Kind::Overloaded, "quota"))
    );
    let counted = r#"{"message":"The input token count (2000000) exceeds the maximum number of tokens allowed"}"#;
    assert_eq!(classify(400, counted).kind, Kind::TooLong);
    assert_eq!(
        classify(
            403,
            r#"{"error":{"message":"the access token is expired"}}"#
        )
        .kind,
        Kind::Unauthorized
    );
    assert_eq!(
        classify(404, r#"{"error":{"message":"gone"}}"#),
        Refusal::new(Kind::Provider, "HTTP 404: gone")
    );
    let exhausted = r#"{"error":{"code":429,"message":"Resource has been exhausted","status":"RESOURCE_EXHAUSTED"}}"#;
    assert_eq!(classify(429, exhausted).kind, Kind::Overloaded);
    let listed =
        r#"[{"error":{"code":400,"message":"Unknown model.","status":"INVALID_ARGUMENT"}}]"#;
    assert_eq!(
        classify(400, listed),
        Refusal::new(Kind::Provider, "HTTP 400: Unknown model.")
    );
    let bad = r#"{"error":{"code":401,"message":"bad","status":"UNAUTHENTICATED"}}"#;
    assert_eq!(classify(401, bad).kind, Kind::Unauthorized);
}
