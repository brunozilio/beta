use super::refusal::error;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{call_input, cut, finished, put, say, seal, think};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Block, Event, Frame, Kind, Model, StopReason, Usage};

struct Tool {
    id: String,
    name: String,
    json: String,
}

#[derive(Default)]
pub struct Fold {
    pub over: bool,
    text_open: bool,
    thinking_open: bool,
    signature: Option<String>,
    tool: Option<Tool>,
    called: bool,
    chars: u64,
    events: u64,
    stop: Option<StopReason>,
    context: Option<f64>,
    window: Option<u64>,
    credits: Option<f64>,
}

impl Fold {
    pub fn new(model: Option<&Model>) -> Self {
        Fold {
            window: model.and_then(|found| found.window),
            ..Fold::default()
        }
    }
}

fn close_text(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.text_open {
        cut(out);
    }
    fold.text_open = false;
}

fn close_thinking(fold: &mut Fold, out: &mut Vec<Event>) {
    if fold.thinking_open {
        seal(out, fold.signature.take(), None);
        cut(out);
    }
    fold.thinking_open = false;
    fold.signature = None;
}

fn close_tool(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    let Some(tool) = fold.tool.take() else {
        return Ok(());
    };
    fold.called = true;
    let input = call_input(&tool.name, &tool.json)?;
    put(
        out,
        Block::ToolUse {
            id: tool.id,
            name: tool.name,
            input,
        },
    );
    Ok(())
}

fn text(fold: &mut Fold, piece: &str, out: &mut Vec<Event>) {
    if piece.is_empty() {
        return;
    }
    close_thinking(fold, out);
    fold.chars += piece.chars().count() as u64;
    fold.text_open = true;
    say(out, piece);
}

fn reasoning(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) {
    let piece = given.text("text");
    if !piece.is_empty() {
        close_text(fold, out);
        fold.thinking_open = true;
        think(out, piece);
    }
    if !given.text("signature").is_empty() {
        fold.signature = Some(given.text("signature").to_string());
    }
}

fn tool(fold: &mut Fold, given: &Value, out: &mut Vec<Event>) -> Step {
    let id = given.text("toolUseId");
    if fold.tool.as_ref().is_some_and(|open| open.id != id) {
        close_tool(fold, out)?;
    }
    if fold.tool.is_none() {
        close_text(fold, out);
        close_thinking(fold, out);
        fold.tool = Some(Tool {
            id: id.to_string(),
            name: given.text("name").to_string(),
            json: String::new(),
        });
    }
    let piece = given.text("input");
    fold.chars += piece.chars().count() as u64;
    if let Some(open) = fold.tool.as_mut() {
        open.json.push_str(piece);
    }
    if given.at("stop") == &Value::Bool(true) {
        close_tool(fold, out)?;
    }
    Ok(())
}

fn metering(fold: &mut Fold, given: &Value) {
    let Some(spent) = given.number("usage") else {
        return;
    };
    if given.text("unit") == "credit" && spent.is_finite() && spent >= 0.0 {
        fold.credits = Some(fold.credits.unwrap_or(0.0) + spent);
    }
}

fn stop_reason(reason: &str) -> StopReason {
    match reason {
        "TOOL_USE" => StopReason::ToolUse,
        "MAX_TOKENS" | "CONTEXT_WINDOW_OVERFLOW" => StopReason::MaxTokens,
        "CONTENT_FILTERED" | "GUARDRAIL_INTERVENED" => StopReason::Refusal,
        _ => StopReason::EndTurn,
    }
}

fn event(fold: &mut Fold, kind: &str, payload: &Value, out: &mut Vec<Event>) -> Step {
    if kind != "initial-response" {
        fold.events += 1;
    }
    if !payload.text("modelId").is_empty() {
        out.push(Event::Served(payload.text("modelId").to_string()));
    }
    match kind {
        "assistantResponseEvent" => text(fold, payload.text("content"), out),
        "reasoningContentEvent" => reasoning(fold, payload, out),
        "toolUseEvent" => tool(fold, payload, out)?,
        "metadataEvent" => {
            if let Some(reason) = payload.at("stopReason").as_str() {
                fold.stop = Some(stop_reason(reason));
            }
        }
        "contextUsageEvent" => {
            if let Some(percent) = payload.number("contextUsagePercentage") {
                fold.context = Some(percent);
            }
        }
        "meteringEvent" => metering(fold, payload),
        "invalidStateEvent" => return fail(Kind::Provider, payload.text("message")),
        _ => {}
    }
    Ok(())
}

fn header<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.as_str())
}

pub fn step(fold: &mut Fold, frame: &Frame, out: &mut Vec<Event>) -> Step {
    let Frame::Binary { headers, payload } = frame else {
        return Ok(());
    };
    let payload = parse(payload)
        .filter(Value::is_object)
        .unwrap_or(Value::Object(Vec::new()));
    match header(headers, ":message-type") {
        Some("exception" | "error") => {
            let kind = header(headers, ":exception-type")
                .or_else(|| header(headers, ":error-code"))
                .unwrap_or("");
            let found = error(kind, &payload);
            fail(found.kind, found.message)
        }
        Some("event") => event(
            fold,
            header(headers, ":event-type").unwrap_or(""),
            &payload,
            out,
        ),
        _ => Ok(()),
    }
}

pub fn end(fold: &mut Fold, out: &mut Vec<Event>) -> Step {
    if fold.events == 0 {
        return fail(Kind::Network, "the answer stopped before it was complete");
    }
    close_thinking(fold, out);
    close_text(fold, out);
    close_tool(fold, out)?;
    let stop = fold.stop.unwrap_or(if fold.called {
        StopReason::ToolUse
    } else {
        StopReason::EndTurn
    });
    let input = match (fold.context, fold.window) {
        (Some(percent), Some(window)) => {
            (percent.clamp(0.0, 100.0) / 100.0 * window as f64).round() as u64
        }
        _ => 0,
    };
    out.push(Event::Usage(Usage {
        input: Some(input),
        output: Some(fold.chars.div_ceil(4)),
        credits: fold.credits,
        ..Usage::default()
    }));
    out.push(Event::Stop(stop));
    finished(&mut fold.over, out);
    Ok(())
}

#[cfg(test)]
mod tests {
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
}
