use super::refusal::error;
use crate::ai_providers::jv::{Jv, parse};
use crate::ai_providers::wires::common::{call_input, cut, finished, put, say, seal, think};
use crate::ai_providers::wires::{Step, fail};
use json::Value;
use sdk::{Block, Event, Frame, Kind, Model, Refusal, StopReason, Usage};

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
    broken: Option<Refusal>,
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

fn close_tool(fold: &mut Fold, out: &mut Vec<Event>) {
    let Some(tool) = fold.tool.take() else {
        return;
    };
    let input = match call_input(&tool.name, &tool.json) {
        Ok(input) => input,
        Err(broken) => {
            fold.broken = Some(broken);
            return;
        }
    };
    fold.called = true;
    put(
        out,
        Block::ToolUse {
            id: tool.id,
            name: tool.name,
            input,
        },
    );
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
        close_tool(fold, out);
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
        close_tool(fold, out);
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
    close_tool(fold, out);
    if let Some(broken) = fold
        .broken
        .take()
        .filter(|_| fold.stop != Some(StopReason::MaxTokens))
    {
        return Err(broken);
    }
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
mod tests;
