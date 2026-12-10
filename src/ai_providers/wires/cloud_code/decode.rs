use super::refusal::error;
use super::search::{billed, grounding, searched, server_tool};
use super::{ORIGIN, is_server_tool};
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{cut, finished, put, say, seal, sse_data, think};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Block, Event, Frame, Kind, Modal, StopReason, Usage};

const REFUSED: [&str; 6] = [
    "SAFETY",
    "RECITATION",
    "BLOCKLIST",
    "PROHIBITED_CONTENT",
    "SPII",
    "IMAGE_SAFETY",
];

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    text_open: bool,
    thinking_open: bool,
    signature: Option<String>,
    calls: u64,
    pub(super) response: String,
    pub(super) model: String,
    pub(super) queries: Vec<String>,
    pub(super) sources: Vec<String>,
    pub(super) open: Vec<String>,
    pub(super) searches: u64,
    finish: Option<String>,
}

pub(super) fn close_text(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.text_open {
        cut(out);
    }
    fold.text_open = false;
}

pub(super) fn close_thinking(fold: &mut Fold, out: &mut Vec<Event>) {
    let signature = fold.signature.take();
    if fold.thinking_open {
        seal(out, signature, Some(ORIGIN));
        cut(out);
    } else if let Some(signature) = signature {
        put(out, signature_block(signature));
    }
    fold.thinking_open = false;
}

fn signature_block(signature: String) -> Block {
    Block::Thinking {
        text: String::new(),
        payload: Some(signature),
        origin: Some(ORIGIN.to_string()),
    }
}

fn call(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    close_text(fold, out);
    close_thinking(fold, out);
    fold.calls += 1;
    let name = given.text("name").to_string();
    let id = match given.text("id") {
        "" => format!(
            "call_{}_{}",
            or_else(&fold.response, "cloud_code"),
            fold.calls
        ),
        known => known.to_string(),
    };
    let input = if given.at("args").is_object() {
        given.at("args").clone()
    } else {
        Value::Object(Vec::new())
    };
    out.push(Event::ToolInput {
        name: name.clone(),
        piece: input.to_json(),
    });
    put(out, Block::ToolUse { id, name, input });
}

pub(super) fn or_else<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() { fallback } else { value }
}

fn part(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    if is_server_tool(given) {
        return server_tool(fold, given, out);
    }
    let signature = Some(given.text("thoughtSignature"))
        .filter(|found| !found.is_empty())
        .map(str::to_string);
    if given.at("thought") == &Value::Bool(true) {
        close_text(fold, out);
        let text = given.text("text");
        if !text.is_empty() {
            fold.thinking_open = true;
        }
        think(out, text);
        if signature.is_some() {
            fold.signature = signature;
        }
        return;
    }
    if let Some(signature) = signature {
        close_text(fold, out);
        close_thinking(fold, out);
        put(out, signature_block(signature));
    }
    if given.at("functionCall").is_object() {
        call(fold, given.at("functionCall"), out);
    } else if !given.text("text").is_empty() {
        close_thinking(fold, out);
        fold.text_open = true;
        say(out, given.text("text"));
    }
}

fn modal_of<'a>(found: &'a mut Vec<(String, Modal)>, name: &str) -> &'a mut Modal {
    if let Some(at) = found.iter().position(|(known, _)| known == name) {
        return &mut found[at].1;
    }
    found.push((name.to_string(), Modal::default()));
    let last = found.len() - 1;
    &mut found[last].1
}

fn by_modality(metadata: &Value) -> Vec<(String, Modal)> {
    let mut found: Vec<(String, Modal)> = Vec::new();
    for (key, apply) in [
        ("promptTokensDetails", 0),
        ("cacheTokensDetails", 1),
        ("candidatesTokensDetails", 2),
    ] {
        for detail in metadata.list(key) {
            let name = detail.text("modality").to_lowercase();
            if ["", "text", "modality_unspecified"].contains(&name.as_str()) {
                continue;
            }
            let tokens = detail.count("tokenCount");
            let modal = modal_of(&mut found, &name);
            match apply {
                0 => modal.input += tokens,
                1 => {
                    modal.cache_read += tokens;
                    modal.input = modal.input.saturating_sub(tokens);
                }
                _ => modal.output += tokens,
            }
        }
    }
    found
}

fn usage(metadata: &Value, out: &mut Vec<Event>) {
    let read = |key: &str| metadata.number(key).unwrap_or(0.0).max(0.0) as u64;
    let cached = read("cachedContentTokenCount");
    out.push(Event::Usage(Usage {
        input: Some(read("promptTokenCount").saturating_sub(cached)),
        output: Some(read("candidatesTokenCount") + read("thoughtsTokenCount")),
        cache_read: Some(cached),
        cache_write: Some(0),
        modalities: by_modality(metadata),
        ..Usage::default()
    }));
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let Some(parsed) = parse(sse_data(frame)).filter(Value::is_object) else {
        return Ok(());
    };
    let chunk = if parsed.at("response").is_object() {
        parsed.at("response")
    } else {
        &parsed
    };
    if chunk.at("error").is_object() {
        let found = error(0, chunk.at("error"));
        return fail(found.kind, found.message);
    }
    if !chunk.text("modelVersion").is_empty() {
        fold.model = chunk.text("modelVersion").to_string();
        out.push(Event::Served(fold.model.clone()));
    }
    if !chunk.text("responseId").is_empty() {
        fold.response = chunk.text("responseId").to_string();
    }
    if chunk.at("usageMetadata").is_object() {
        usage(chunk.at("usageMetadata"), out);
    }
    let Some(candidate) = chunk.list("candidates").first() else {
        return Ok(());
    };
    for each in candidate.at("content").list("parts") {
        part(fold, each, out);
    }
    if candidate.at("groundingMetadata").is_object() {
        grounding(fold, candidate.at("groundingMetadata"));
    }
    billed(fold, out);
    if !candidate.text("finishReason").is_empty() {
        fold.finish = Some(candidate.text("finishReason").to_string());
    }
    Ok(())
}

pub fn end(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    let Some(reason) = fold.finish.clone() else {
        return fail(Kind::Network, "the answer stopped before it was complete");
    };
    close_thinking(fold, out);
    close_text(fold, out);
    searched(fold, out);
    if reason == "MALFORMED_FUNCTION_CALL" || reason == "UNEXPECTED_TOOL_CALL" {
        return fail(Kind::Provider, format!("the model ended with {reason}"));
    }
    let stop = if reason == "MAX_TOKENS" {
        StopReason::MaxTokens
    } else if REFUSED.contains(&reason.as_str()) {
        StopReason::Refusal
    } else if fold.calls > 0 {
        StopReason::ToolUse
    } else {
        StopReason::EndTurn
    };
    out.push(Event::Stop(stop));
    finished(&mut fold.over, out);
    Ok(())
}

#[cfg(test)]
mod tests {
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
                usage.cache_write,
                usage.searches
            ),
            (100, 10, 20, 0, 0)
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
            classify(403, r#"{"error":{"message":"no"}}"#).kind,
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
}
